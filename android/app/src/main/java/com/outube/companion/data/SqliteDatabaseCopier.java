package com.outube.companion.data;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;

/**
 * Copies a SQLite database file selected through Android's stock file manager
 * (Storage Access Framework / Google Drive) into app-private storage so SQLite
 * can open it via a seekable local path strictly in read-only mode.
 *
 * Uses atomic temp-file writes and verifies the 16-byte SQLite magic header
 * before replacing any previously linked copy.
 */
public final class SqliteDatabaseCopier {

    public static final String LOCAL_DB_FILENAME = "linked_yt_outlier_radar.db";
    private static final String TEMP_DB_FILENAME = "linked_yt_outlier_radar.db.tmp";
    private static final int BUFFER_SIZE = 64 * 1024;
    private static final long MAX_DB_BYTES = 512L * 1024L * 1024L; // 512 MB safety cap
    private static final byte[] SQLITE_MAGIC = "SQLite format 3\0".getBytes(StandardCharsets.US_ASCII);

    private SqliteDatabaseCopier() {}

    public static final class RemoteMetadata {
        public final long lastModifiedEpochMs;
        public final long sizeBytes;
        @Nullable public final String displayName;

        public RemoteMetadata(long lastModifiedEpochMs, long sizeBytes, @Nullable String displayName) {
            this.lastModifiedEpochMs = lastModifiedEpochMs;
            this.sizeBytes = sizeBytes;
            this.displayName = displayName;
        }
    }

    public static final class CopyResult {
        @NonNull public final File dbFile;
        @NonNull public final String displayName;
        public final long sizeBytes;
        public final long copiedAtEpochMs;
        public final long remoteLastModifiedEpochMs;
        @NonNull public final String contentSha256;
        public final boolean changed;

        public CopyResult(
                @NonNull File dbFile,
                @NonNull String displayName,
                long sizeBytes,
                long copiedAtEpochMs,
                long remoteLastModifiedEpochMs,
                @NonNull String contentSha256,
                boolean changed
        ) {
            this.dbFile = dbFile;
            this.displayName = displayName;
            this.sizeBytes = sizeBytes;
            this.copiedAtEpochMs = copiedAtEpochMs;
            this.remoteLastModifiedEpochMs = remoteLastModifiedEpochMs;
            this.contentSha256 = contentSha256;
            this.changed = changed;
        }
    }

    @NonNull
    public static File getLocalDatabaseFile(@NonNull Context context) {
        return new File(context.getFilesDir(), LOCAL_DB_FILENAME);
    }

    @NonNull
    public static RemoteMetadata queryRemoteMetadata(@NonNull ContentResolver resolver, @NonNull Uri uri) {
        long lastModified = 0L;
        long size = -1L;
        String displayName = null;
        String[] projection = new String[]{
                OpenableColumns.DISPLAY_NAME,
                OpenableColumns.SIZE,
                DocumentsContract.Document.COLUMN_LAST_MODIFIED,
        };
        try (Cursor cursor = resolver.query(uri, projection, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (nameIdx >= 0 && !cursor.isNull(nameIdx)) {
                    displayName = cursor.getString(nameIdx);
                }
                int sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE);
                if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                    size = cursor.getLong(sizeIdx);
                }
                int modIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_LAST_MODIFIED);
                if (modIdx >= 0 && !cursor.isNull(modIdx)) {
                    lastModified = cursor.getLong(modIdx);
                }
            }
        } catch (Exception ignored) {
            // Some providers reject COLUMN_LAST_MODIFIED; fall back to basic query below.
            displayName = queryDisplayName(resolver, uri);
        }
        if (displayName == null || displayName.isBlank()) {
            displayName = queryDisplayName(resolver, uri);
        }
        return new RemoteMetadata(lastModified, size, displayName);
    }

    @NonNull
    public static CopyResult copyFromUri(@NonNull Context context, @NonNull Uri uri) throws IOException {
        return copyFromUri(context, uri, null);
    }

    @NonNull
    public static CopyResult copyFromUri(
            @NonNull Context context,
            @NonNull Uri uri,
            @Nullable String previousSha256
    ) throws IOException {
        if (!"content".equalsIgnoreCase(uri.getScheme())) {
            throw new IOException("Only content:// files selected from Android's file manager are allowed.");
        }
        ContentResolver resolver = context.getContentResolver();
        RemoteMetadata meta = queryRemoteMetadata(resolver, uri);
        String displayName = meta.displayName;

        File targetFile = new File(context.getFilesDir(), LOCAL_DB_FILENAME);
        File tempFile = new File(context.getFilesDir(), TEMP_DB_FILENAME);

        if (tempFile.exists()) {
            //noinspection ResultOfMethodCallIgnored
            tempFile.delete();
        }

        MessageDigest digest = createSha256Digest();
        long totalBytes = 0L;
        try (InputStream in = resolver.openInputStream(uri)) {
            if (in == null) {
                throw new IOException("Could not open the selected file stream from Google Drive / file manager.");
            }
            try (FileOutputStream out = new FileOutputStream(tempFile, false)) {
                byte[] buffer = new byte[BUFFER_SIZE];
                int read;
                while ((read = in.read(buffer)) != -1) {
                    totalBytes += read;
                    if (totalBytes > MAX_DB_BYTES) {
                        throw new IOException("Database file exceeds the 512 MB safety limit.");
                    }
                    if (digest != null) {
                        digest.update(buffer, 0, read);
                    }
                    out.write(buffer, 0, read);
                }
                out.getFD().sync();
            }
        } catch (SecurityException se) {
            cleanupTemp(tempFile);
            throw new IOException("Read permission expired for this file. Please re-link it from the file manager.", se);
        } catch (IOException ioe) {
            cleanupTemp(tempFile);
            throw ioe;
        }

        if (totalBytes < SQLITE_MAGIC.length) {
            cleanupTemp(tempFile);
            throw new IOException("The selected file is too small to be a valid SQLite database.");
        }

        if (!hasValidSqliteHeader(tempFile)) {
            cleanupTemp(tempFile);
            throw new IOException("The selected file is not a valid SQLite 3 database (.db). Choose yt_outlier_radar.db.");
        }

        String newSha256 = digest != null ? toHex(digest.digest()) : Long.toHexString(totalBytes) + ":" + Long.toHexString(meta.lastModifiedEpochMs);
        String effectivePrevHash = previousSha256;
        if ((effectivePrevHash == null || effectivePrevHash.isEmpty()) && targetFile.exists()) {
            effectivePrevHash = computeSha256(targetFile);
        }
        boolean changed = !targetFile.exists() || !newSha256.equals(effectivePrevHash);

        if (!changed) {
            cleanupTemp(tempFile);
            return new CopyResult(
                    targetFile,
                    displayName != null && !displayName.isBlank() ? displayName : LOCAL_DB_FILENAME,
                    targetFile.length(),
                    System.currentTimeMillis(),
                    meta.lastModifiedEpochMs,
                    newSha256,
                    false
            );
        }

        if (targetFile.exists() && !targetFile.delete()) {
            cleanupTemp(tempFile);
            throw new IOException("Could not replace the existing cached database copy.");
        }

        if (!tempFile.renameTo(targetFile)) {
            cleanupTemp(tempFile);
            throw new IOException("Could not finalize the local read-only database copy.");
        }

        return new CopyResult(
                targetFile,
                displayName != null && !displayName.isBlank() ? displayName : LOCAL_DB_FILENAME,
                targetFile.length(),
                System.currentTimeMillis(),
                meta.lastModifiedEpochMs,
                newSha256,
                true
        );
    }

    @NonNull
    public static String computeSha256(@NonNull File file) {
        MessageDigest digest = createSha256Digest();
        if (digest == null) return "";
        byte[] buffer = new byte[BUFFER_SIZE];
        try (FileInputStream fis = new FileInputStream(file)) {
            int read;
            while ((read = fis.read(buffer)) != -1) {
                digest.update(buffer, 0, read);
            }
            return toHex(digest.digest());
        } catch (IOException e) {
            return "";
        }
    }

    @Nullable
    private static MessageDigest createSha256Digest() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            return null;
        }
    }

    @NonNull
    private static String toHex(@NonNull byte[] bytes) {
        char[] hexChars = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            int v = bytes[i] & 0xFF;
            out[i * 2] = hexChars[v >>> 4];
            out[i * 2 + 1] = hexChars[v & 0x0F];
        }
        return new String(out);
    }

    public static void clearLocalCopy(@NonNull Context context) {
        File local = getLocalDatabaseFile(context);
        if (local.exists()) {
            //noinspection ResultOfMethodCallIgnored
            local.delete();
        }
        File temp = new File(context.getFilesDir(), TEMP_DB_FILENAME);
        cleanupTemp(temp);
    }

    public static boolean hasValidSqliteHeader(@NonNull File file) {
        byte[] header = new byte[SQLITE_MAGIC.length];
        try (FileInputStream fis = new FileInputStream(file)) {
            int offset = 0;
            while (offset < header.length) {
                int read = fis.read(header, offset, header.length - offset);
                if (read == -1) {
                    return false;
                }
                offset += read;
            }
            return Arrays.equals(header, SQLITE_MAGIC);
        } catch (IOException e) {
            return false;
        }
    }

    @Nullable
    public static String queryDisplayName(@NonNull ContentResolver resolver, @NonNull Uri uri) {
        String[] projection = new String[]{OpenableColumns.DISPLAY_NAME};
        try (Cursor cursor = resolver.query(uri, projection, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0 && !cursor.isNull(idx)) {
                    return cursor.getString(idx);
                }
            }
        } catch (Exception ignored) {
            // Fall back to URI segment below.
        }
        return uri.getLastPathSegment();
    }

    private static void cleanupTemp(@NonNull File tempFile) {
        if (tempFile.exists()) {
            //noinspection ResultOfMethodCallIgnored
            tempFile.delete();
        }
    }
}
