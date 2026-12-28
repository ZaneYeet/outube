package com.outube.companion.data;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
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

    public static final class CopyResult {
        @NonNull public final File dbFile;
        @NonNull public final String displayName;
        public final long sizeBytes;
        public final long copiedAtEpochMs;

        public CopyResult(@NonNull File dbFile, @NonNull String displayName, long sizeBytes, long copiedAtEpochMs) {
            this.dbFile = dbFile;
            this.displayName = displayName;
            this.sizeBytes = sizeBytes;
            this.copiedAtEpochMs = copiedAtEpochMs;
        }
    }

    @NonNull
    public static File getLocalDatabaseFile(@NonNull Context context) {
        return new File(context.getFilesDir(), LOCAL_DB_FILENAME);
    }

    @NonNull
    public static CopyResult copyFromUri(@NonNull Context context, @NonNull Uri uri) throws IOException {
        if (!"content".equalsIgnoreCase(uri.getScheme())) {
            throw new IOException("Only content:// files selected from Android's file manager are allowed.");
        }
        ContentResolver resolver = context.getContentResolver();
        String displayName = queryDisplayName(resolver, uri);

        File targetFile = new File(context.getFilesDir(), LOCAL_DB_FILENAME);
        File tempFile = new File(context.getFilesDir(), TEMP_DB_FILENAME);

        if (tempFile.exists()) {
            //noinspection ResultOfMethodCallIgnored
            tempFile.delete();
        }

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
                System.currentTimeMillis()
        );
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
