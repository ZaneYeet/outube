package com.outube.companion.data;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.time.Duration;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Formatting and fuzzy search helpers matching src/models.rs.
 */
public final class Formatters {

    private Formatters() {}

    @NonNull
    public static String formatCompactCount(long count) {
        if (count >= 1_000_000_000L) {
            return String.format(Locale.US, "%.1fB", count / 1_000_000_000.0);
        } else if (count >= 1_000_000L) {
            return String.format(Locale.US, "%.1fM", count / 1_000_000.0);
        } else if (count >= 1_000L) {
            return String.format(Locale.US, "%.1fK", count / 1_000.0);
        }
        return Long.toString(Math.max(0L, count));
    }

    @NonNull
    public static String formatVph(double vph) {
        double safe = Math.max(0.0, vph);
        if (safe >= 100_000.0) {
            return String.format(Locale.US, "%.0fK/h", safe / 1_000.0);
        } else if (safe >= 1_000.0) {
            return String.format(Locale.US, "%.1fK/h", safe / 1_000.0);
        }
        return String.format(Locale.US, "%.0f/h", safe);
    }

    @NonNull
    public static String formatDuration(int seconds) {
        int safe = Math.max(0, seconds);
        int h = safe / 3600;
        int m = (safe % 3600) / 60;
        int s = safe % 60;
        if (h > 0) {
            return String.format(Locale.US, "%d:%02d:%02d", h, m, s);
        }
        return String.format(Locale.US, "%d:%02d", m, s);
    }

    @NonNull
    public static String formatAge(@Nullable String isoTimestamp, long nowEpochMs) {
        long publishedMs = parseIsoToEpochMs(isoTimestamp);
        if (publishedMs <= 0L) return "—";
        long hours = Math.max(0L, (nowEpochMs - publishedMs) / 3_600_000L);
        if (hours < 1L) {
            long mins = Math.max(1L, (nowEpochMs - publishedMs) / 60_000L);
            return mins + "m";
        } else if (hours < 48L) {
            return hours + "h";
        } else if (hours < 24L * 14L) {
            return (hours / 24L) + "d";
        } else if (hours < 24L * 60L) {
            return (hours / (24L * 7L)) + "w";
        }
        return (hours / (24L * 30L)) + "mo";
    }

    @NonNull
    public static String formatDateShort(@Nullable String isoTimestamp) {
        if (isoTimestamp == null || isoTimestamp.length() < 10) return "—";
        return isoTimestamp.substring(0, 10);
    }

    @NonNull
    public static String formatFileSize(long bytes) {
        if (bytes >= 1_048_576L) {
            return String.format(Locale.US, "%.2f MB", bytes / 1_048_576.0);
        } else if (bytes >= 1024L) {
            return String.format(Locale.US, "%.0f KB", bytes / 1024.0);
        }
        return bytes + " B";
    }

    public static long parseIsoToEpochMs(@Nullable String isoTimestamp) {
        if (isoTimestamp == null || isoTimestamp.isBlank()) return 0L;
        try {
            return OffsetDateTime.parse(isoTimestamp).toInstant().toEpochMilli();
        } catch (Exception ignored) {
            try {
                return Instant.parse(isoTimestamp).toEpochMilli();
            } catch (Exception ignored2) {
                return 0L;
            }
        }
    }

    public static double hoursSince(@Nullable String isoTimestamp, long nowEpochMs) {
        long ms = parseIsoToEpochMs(isoTimestamp);
        if (ms <= 0L) return Double.MAX_VALUE;
        return Math.max(0.0, (nowEpochMs - ms) / 3_600_000.0);
    }

    public static boolean fuzzyMatches(@NonNull String haystack, @NonNull String query) {
        String q = query.trim().toLowerCase(Locale.ROOT);
        if (q.isEmpty()) return true;
        String h = haystack.toLowerCase(Locale.ROOT);
        if (h.contains(q)) return true;

        String hCompact = compactAlphaNum(h);
        String qCompact = compactAlphaNum(q);
        if (!qCompact.isEmpty() && hCompact.contains(qCompact)) return true;

        List<String> words = splitAlphaNumWords(h);
        String[] tokens = q.split("\\s+");
        for (String token : tokens) {
            if (token.isEmpty()) continue;
            int maxDist = token.length() <= 4 ? 1 : 2;
            boolean matched = false;
            for (String word : words) {
                if (word.contains(token) || editDistanceBounded(word, token, maxDist) <= maxDist) {
                    matched = true;
                    break;
                }
            }
            if (!matched) return false;
        }
        return true;
    }

    @NonNull
    private static String compactAlphaNum(@NonNull String s) {
        StringBuilder sb = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
                sb.append(c);
            }
        }
        return sb.toString();
    }

    @NonNull
    private static List<String> splitAlphaNumWords(@NonNull String s) {
        List<String> out = new ArrayList<>();
        StringBuilder cur = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
                cur.append(c);
            } else if (cur.length() > 0) {
                out.add(cur.toString());
                cur.setLength(0);
            }
        }
        if (cur.length() > 0) out.add(cur.toString());
        return out;
    }

    private static int editDistanceBounded(@NonNull String a, @NonNull String b, int maxDist) {
        if (Math.abs(a.length() - b.length()) > maxDist) {
            return maxDist + 1;
        }
        int[] prev = new int[b.length() + 1];
        int[] curr = new int[b.length() + 1];
        for (int j = 0; j <= b.length(); j++) {
            prev[j] = j;
        }
        for (int i = 0; i < a.length(); i++) {
            char ac = a.charAt(i);
            curr[0] = i + 1;
            int rowMin = curr[0];
            for (int j = 0; j < b.length(); j++) {
                int cost = (ac == b.charAt(j)) ? 0 : 1;
                int v = Math.min(prev[j + 1] + 1, curr[j] + 1);
                v = Math.min(v, prev[j] + cost);
                curr[j + 1] = v;
                if (v < rowMin) rowMin = v;
            }
            if (rowMin > maxDist) {
                return maxDist + 1;
            }
            int[] tmp = prev;
            prev = curr;
            curr = tmp;
        }
        return prev[b.length()];
    }

    @SuppressWarnings("unused")
    private static String unused() {
        return Duration.ZERO.toString();
    }
}
