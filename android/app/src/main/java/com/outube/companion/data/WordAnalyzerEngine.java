package com.outube.companion.data;

import androidx.annotation.NonNull;

import com.outube.companion.model.VideoRecord;
import com.outube.companion.model.WordAnalysisReport;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/**
 * Local, zero-AI exact whole-word outlier scoring engine matching
 * src/analytics/mod.rs (analyze_word_locally) and src/models.rs
 * (matches_exact_search_query / contains_whole_phrase).
 *
 * Rules:
 * - Video titles ONLY (never channel names).
 * - Exact whole-word/phrase boundary matching ONLY (never fuzzy search).
 * - Supports uppercase " OR " operator, "-exclude", -"phrase", and "exact phrase".
 * - Multiple space-separated positive terms must all appear in the title.
 */
public final class WordAnalyzerEngine {

    private static final int MAX_TOP_VIDEOS = 30;

    private WordAnalyzerEngine() {}

    @NonNull
    public static WordAnalysisReport analyzeWordLocally(
            @NonNull List<VideoRecord> videos,
            @NonNull String query
    ) {
        String trimmed = query.trim();
        if (trimmed.isEmpty()) {
            return new WordAnalysisReport(
                    "",
                    0,
                    0.0,
                    0.0,
                    0.0,
                    0L,
                    Collections.emptyList()
            );
        }

        List<VideoRecord> matched = new ArrayList<>();
        for (VideoRecord v : videos) {
            if (matchesExactSearchQuery(v.getTitle(), trimmed)) {
                matched.add(v);
            }
        }

        if (matched.isEmpty()) {
            return new WordAnalysisReport(
                    trimmed,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    0L,
                    Collections.emptyList()
            );
        }

        matched.sort((a, b) -> Double.compare(b.getOutlierScore(), a.getOutlierScore()));

        int matchCount = matched.size();
        long totalViews = 0L;
        double sumScore = 0.0;
        int highSignalCount = 0;
        List<Double> scores = new ArrayList<>(matchCount);

        for (VideoRecord v : matched) {
            totalViews += v.getViews();
            double s = v.getOutlierScore();
            sumScore += s;
            scores.add(s);
            if (s >= 3.0) {
                highSignalCount++;
            }
        }

        double avgOutlier = sumScore / matchCount;
        scores.sort(Comparator.naturalOrder());
        double medianOutlier;
        int mid = scores.size() / 2;
        if (scores.size() % 2 == 1) {
            medianOutlier = scores.get(mid);
        } else {
            medianOutlier = (scores.get(mid - 1) + scores.get(mid)) / 2.0;
        }
        double highSignalPct = ((double) highSignalCount / (double) matchCount) * 100.0;

        List<VideoRecord> topVideos = matched.size() > MAX_TOP_VIDEOS
                ? new ArrayList<>(matched.subList(0, MAX_TOP_VIDEOS))
                : matched;

        return new WordAnalysisReport(
                trimmed,
                matchCount,
                avgOutlier,
                medianOutlier,
                highSignalPct,
                totalViews,
                topVideos
        );
    }

    /**
     * Exact whole-word/phrase query matcher (title only, no fuzzy search).
     */
    public static boolean matchesExactSearchQuery(@NonNull String title, @NonNull String query) {
        String q = query.trim();
        if (q.isEmpty()) return true;

        String[] rawGroups = q.split(" OR ");
        List<String> groups = new ArrayList<>();
        for (String g : rawGroups) {
            String trimmed = g.trim();
            if (!trimmed.isEmpty()) {
                groups.add(trimmed);
            }
        }
        if (groups.isEmpty()) return true;

        for (String group : groups) {
            if (matchesGroup(title, group)) {
                return true;
            }
        }
        return false;
    }

    private static boolean matchesGroup(@NonNull String title, @NonNull String group) {
        int i = 0;
        int n = group.length();
        while (i < n) {
            while (i < n && Character.isWhitespace(group.charAt(i))) {
                i++;
            }
            if (i >= n) break;

            boolean negated = false;
            if (group.charAt(i) == '-') {
                negated = true;
                i++;
            }

            boolean isQuoted = i < n && group.charAt(i) == '"';
            StringBuilder buf = new StringBuilder();
            if (isQuoted) {
                i++; // consume opening quote
                while (i < n) {
                    char ch = group.charAt(i++);
                    if (ch == '"') break;
                    buf.append(ch);
                }
            } else {
                while (i < n && !Character.isWhitespace(group.charAt(i))) {
                    buf.append(group.charAt(i++));
                }
            }

            String term = buf.toString().trim();
            if (term.isEmpty()) continue;

            boolean matched = containsWholePhrase(title, term);
            if (negated && matched) {
                return false;
            }
            if (!negated && !matched) {
                return false;
            }
        }
        return true;
    }

    /**
     * Case-insensitive, Unicode-aware whole-word/phrase check.
     */
    public static boolean containsWholePhrase(@NonNull String haystack, @NonNull String phrase) {
        String p = phrase.trim().toLowerCase(Locale.ROOT);
        if (p.isEmpty()) return true;
        String h = haystack.toLowerCase(Locale.ROOT);

        int searchFrom = 0;
        while (searchFrom <= h.length() - p.length()) {
            int idx = h.indexOf(p, searchFrom);
            if (idx < 0) {
                return false;
            }
            int end = idx + p.length();
            boolean beforeOk = idx == 0 || !Character.isLetterOrDigit(h.codePointBefore(idx));
            boolean afterOk = end >= h.length() || !Character.isLetterOrDigit(h.codePointAt(end));
            if (beforeOk && afterOk) {
                return true;
            }
            searchFrom = idx + 1;
        }
        return false;
    }
}
