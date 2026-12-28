package com.outube.companion.data;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.net.URI;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Strict URL and identifier validation for untrusted SQLite database fields.
 * Prevents arbitrary Intent URI launches (intent://, javascript:, file://, phishing)
 * and restricts thumbnail fetching to official YouTube image CDN hosts over HTTPS.
 */
public final class UrlSecurity {

    private static final Pattern VIDEO_ID_PATTERN = Pattern.compile("^[A-Za-z0-9_-]{1,64}$");

    private static final Set<String> ALLOWED_VIDEO_HOSTS = new HashSet<>(Arrays.asList(
            "youtube.com",
            "www.youtube.com",
            "m.youtube.com",
            "youtu.be"
    ));

    private static final Set<String> ALLOWED_THUMBNAIL_HOSTS = new HashSet<>(Arrays.asList(
            "i.ytimg.com",
            "i1.ytimg.com",
            "i2.ytimg.com",
            "i3.ytimg.com",
            "i4.ytimg.com",
            "i9.ytimg.com",
            "img.youtube.com",
            "yt3.ggpht.com",
            "yt3.googleusercontent.com"
    ));

    private UrlSecurity() {}

    /**
     * Returns a validated HTTPS YouTube watch URL, or null if neither rawUrl
     * nor videoId is safe.
     */
    @Nullable
    public static String sanitizeYouTubeWatchUrl(@Nullable String rawUrl, @Nullable String videoId) {
        if (rawUrl != null && !rawUrl.isBlank()) {
            URI parsed = parseStrictHttpsUri(rawUrl.trim(), ALLOWED_VIDEO_HOSTS);
            if (parsed != null) {
                return parsed.toString();
            }
        }
        if (videoId != null && VIDEO_ID_PATTERN.matcher(videoId.trim()).matches()) {
            return "https://www.youtube.com/watch?v=" + videoId.trim();
        }
        return null;
    }

    /**
     * Returns true only for HTTPS URLs targeting allowlisted YouTube thumbnail
     * CDN hosts with default port and no embedded userinfo.
     */
    public static boolean isAllowedThumbnailUrl(@Nullable String rawUrl) {
        if (rawUrl == null || rawUrl.isBlank()) {
            return false;
        }
        return parseStrictHttpsUri(rawUrl.trim(), ALLOWED_THUMBNAIL_HOSTS) != null;
    }

    @Nullable
    private static URI parseStrictHttpsUri(@NonNull String raw, @NonNull Set<String> allowedHosts) {
        try {
            URI uri = new URI(raw);
            String scheme = uri.getScheme();
            if (scheme == null || !"https".equalsIgnoreCase(scheme)) {
                return null;
            }
            if (uri.getRawUserInfo() != null) {
                return null;
            }
            int port = uri.getPort();
            if (port != -1 && port != 443) {
                return null;
            }
            String host = uri.getHost();
            if (host == null) {
                return null;
            }
            String lowerHost = host.toLowerCase(Locale.ROOT);
            if (!allowedHosts.contains(lowerHost)) {
                return null;
            }
            return uri;
        } catch (Exception e) {
            return null;
        }
    }
}
