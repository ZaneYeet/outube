package com.outube.companion.data;

import androidx.annotation.NonNull;

import com.outube.companion.model.FormatCluster;
import com.outube.companion.model.VideoRecord;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Word-boundary-safe local title format clustering engine ported directly
 * from src/analytics/mod.rs::detect_title_formats. Zero AI required.
 */
public final class FormatClusterEngine {

    private static final Set<String> NUMBER_WORDS = new HashSet<>(Arrays.asList(
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"
    ));

    private static final Set<String> DURATION_WORDS = new HashSet<>(Arrays.asList(
            "hour", "hours", "day", "days", "week", "weeks"
    ));

    private static final Set<String> LISTICLE_NOUNS = new HashSet<>(Arrays.asList(
            "ways", "things", "secrets", "mistakes", "tips", "rules", "reasons",
            "habits", "lessons", "signs", "hacks", "facts", "steps", "tricks"
    ));

    private FormatClusterEngine() {}

    @NonNull
    public static List<FormatCluster> buildLocalClusters(@NonNull List<VideoRecord> videos) {
        Map<String, List<VideoRecord>> buckets = new LinkedHashMap<>();

        for (VideoRecord video : videos) {
            List<String> matched = detectTitleFormats(video.getTitle());
            for (String label : matched) {
                buckets.computeIfAbsent(label, k -> new ArrayList<>()).add(video);
            }
        }

        List<FormatCluster> clusters = new ArrayList<>();
        for (Map.Entry<String, List<VideoRecord>> entry : buckets.entrySet()) {
            List<VideoRecord> list = entry.getValue();
            if (list.isEmpty()) continue;

            list.sort((a, b) -> Double.compare(b.getOutlierScore(), a.getOutlierScore()));

            double scoreSum = 0.0;
            long totalViews = 0L;
            for (VideoRecord v : list) {
                scoreSum += v.getOutlierScore();
                totalViews += v.getViews();
            }
            double avgScore = scoreSum / list.size();
            List<VideoRecord> topSample = list.size() > 8
                    ? new ArrayList<>(list.subList(0, 8))
                    : list;

            clusters.add(new FormatCluster(
                    entry.getKey(),
                    "",
                    list.size(),
                    avgScore,
                    totalViews,
                    topSample,
                    false
            ));
        }

        clusters.sort(Comparator
                .comparingDouble(FormatCluster::getAvgOutlierScore)
                .reversed()
                .thenComparingInt(FormatCluster::getMatchCount).reversed());

        return clusters;
    }

    @NonNull
    public static List<String> detectTitleFormats(@NonNull String title) {
        List<String> tokens = tokenizeTitle(title);
        if (tokens.isEmpty()) {
            return new ArrayList<>();
        }
        List<String> out = new ArrayList<>();

        // 1. How I [Verb / Result]
        if (startsWithSeq(tokens, "how", "i")
                || startsWithSeq(tokens, "how", "i'd")
                || containsSeq(tokens, "how", "i")) {
            out.add("How I [Verb / Result]");
        }

        // 2. Why [Topic / Belief] Fails
        int whyLimit = Math.min(3, tokens.size());
        for (int i = 0; i < whyLimit; i++) {
            if ("why".equals(tokens.get(i))) {
                out.add("Why [Topic / Belief] Fails");
                break;
            }
        }

        // 3. Every [Topic] Explained
        boolean hasExplained = tokens.contains("explained");
        if ((hasExplained && (tokens.contains("every") || tokens.contains("all") || containsSeq(tokens, "explained", "in")))
                || ("every".equals(tokens.get(0)) && hasExplained)) {
            out.add("Every [Topic] Explained");
        }

        // 4. I Tried [Challenge]
        boolean hasFirstPersonChallenge = containsSeq(tokens, "i", "tried")
                || containsSeq(tokens, "i", "spent")
                || containsSeq(tokens, "i", "survived")
                || containsSeq(tokens, "i", "tested")
                || containsSeq(tokens, "i", "built")
                || containsSeq(tokens, "i", "lived");
        boolean hasDurationChallenge = false;
        boolean hasActor = tokens.contains("i") || tokens.contains("we") || tokens.contains("my");
        if (hasActor && tokens.size() >= 3) {
            for (int i = 0; i <= tokens.size() - 3; i++) {
                if ("for".equals(tokens.get(i))
                        && isNumberToken(tokens.get(i + 1))
                        && DURATION_WORDS.contains(tokens.get(i + 2))) {
                    hasDurationChallenge = true;
                    break;
                }
            }
        }
        if (hasFirstPersonChallenge || hasDurationChallenge) {
            out.add("I Tried [Challenge]");
        }

        // 5. I Ranked Every [Item]
        boolean isRanking = containsSeq(tokens, "i", "ranked")
                || containsSeq(tokens, "ranking", "every")
                || containsSeq(tokens, "ranking", "all")
                || containsSeq(tokens, "ranking", "the")
                || containsSeq(tokens, "tier", "list")
                || (tokens.contains("ranking") && tokens.size() >= 3);
        if (isRanking) {
            out.add("I Ranked Every [Item]");
        }

        // 6. What If [Scenario]?
        if (containsSeq(tokens, "what", "if")) {
            out.add("What If [Scenario]?");
        }

        // 7. [A] vs [B]
        if (tokens.size() >= 3) {
            for (int i = 1; i < tokens.size() - 1; i++) {
                String t = tokens.get(i);
                if ("vs".equals(t) || "versus".equals(t)) {
                    out.add("[A] vs [B]");
                    break;
                }
            }
        }

        // 8. [Number] Things / Secrets
        for (int i = 0; i < tokens.size(); i++) {
            if (!isNumberToken(tokens.get(i))) continue;
            int end = Math.min(tokens.size(), i + 4);
            boolean matchedNoun = false;
            for (int j = i + 1; j < end; j++) {
                if (LISTICLE_NOUNS.contains(tokens.get(j))) {
                    matchedNoun = true;
                    break;
                }
            }
            if (matchedNoun) {
                out.add("[Number] Things / Secrets");
                break;
            }
        }

        return out;
    }

    @NonNull
    private static List<String> tokenizeTitle(@NonNull String title) {
        List<String> tokens = new ArrayList<>();
        StringBuilder cur = new StringBuilder();
        for (int i = 0; i < title.length(); i++) {
            char ch = title.charAt(i);
            if (Character.isLetterOrDigit(ch)) {
                cur.append(Character.toLowerCase(ch));
            } else if ((ch == '\'' || ch == '\u2019') && cur.length() > 0) {
                cur.append('\'');
            } else if (cur.length() > 0) {
                flushToken(tokens, cur);
            }
        }
        if (cur.length() > 0) {
            flushToken(tokens, cur);
        }
        return tokens;
    }

    private static void flushToken(@NonNull List<String> tokens, @NonNull StringBuilder cur) {
        while (cur.length() > 0 && cur.charAt(cur.length() - 1) == '\'') {
            cur.setLength(cur.length() - 1);
        }
        if (cur.length() > 0) {
            tokens.add(cur.toString().toLowerCase(Locale.ROOT));
            cur.setLength(0);
        }
    }

    private static boolean containsSeq(@NonNull List<String> tokens, @NonNull String... seq) {
        if (seq.length == 0 || tokens.size() < seq.length) return false;
        int limit = tokens.size() - seq.length;
        for (int i = 0; i <= limit; i++) {
            boolean ok = true;
            for (int j = 0; j < seq.length; j++) {
                if (!tokens.get(i + j).equals(seq[j])) {
                    ok = false;
                    break;
                }
            }
            if (ok) return true;
        }
        return false;
    }

    private static boolean startsWithSeq(@NonNull List<String> tokens, @NonNull String... seq) {
        if (tokens.size() < seq.length) return false;
        for (int i = 0; i < seq.length; i++) {
            if (!tokens.get(i).equals(seq[i])) return false;
        }
        return true;
    }

    private static boolean isNumberToken(@NonNull String token) {
        if (NUMBER_WORDS.contains(token)) return true;
        if (token.isEmpty()) return false;
        for (int i = 0; i < token.length(); i++) {
            char c = token.charAt(i);
            if (c < '0' || c > '9') return false;
        }
        return true;
    }
}
