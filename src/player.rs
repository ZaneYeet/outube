use std::process::{Child, Command};
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result, anyhow};

/// Process-wide handle to the active ephemeral player child process so
/// clicking Play on another video replaces the existing window cleanly.
fn active_player_child() -> &'static Mutex<Option<Child>> {
    static CELL: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

/// Strictly validate a YouTube video ID before passing it to the player or HTML.
pub fn is_valid_video_id(id: &str) -> bool {
    let len = id.len();
    (8..=32).contains(&len)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Spawn an ephemeral, zero-idle-overhead WebView2 player child process for
/// `video_id`. When the video finishes or the user closes the window, the
/// child process exits and Windows immediately reclaims 100% of its RAM/GPU.
pub fn spawn_video_player(video_id: &str) -> Result<()> {
    let clean_id = video_id.trim();
    if !is_valid_video_id(clean_id) {
        return Err(anyhow!("invalid YouTube video ID: {clean_id}"));
    }

    let exe = std::env::current_exe().context("failed to locate OuTube executable")?;
    let mut guard = active_player_child()
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    // Terminate any previous player asynchronously without blocking the UI thread.
    if let Some(mut prev) = guard.take() {
        let _ = prev.kill();
    }

    let child = Command::new(exe)
        .arg("--play-video")
        .arg(clean_id)
        .spawn()
        .context("failed to spawn ephemeral video player process")?;

    *guard = Some(child);
    Ok(())
}

/// Run the standalone ephemeral WebView2 player window hosting the official
/// YouTube embed player. Exits immediately when the video ends or when
/// the user closes the window / presses Escape.
#[cfg(windows)]
pub fn run_video_player_window(video_id: &str) {
    use std::borrow::Cow;

    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use wry::http::{Response, header::CONTENT_TYPE};
    use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

    enum PlayerEvent {
        Close,
        OpenInBrowser,
    }

    let clean_id = video_id.trim().to_string();
    if !is_valid_video_id(&clean_id) {
        crate::logger::warn(format!("Player aborted: invalid video ID '{clean_id}'"));
        return;
    }

    let html = build_player_html(&clean_id);
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("yt-outlier-radar")
        .join("webview-player");
    let _ = std::fs::create_dir_all(&data_dir);

    let event_loop = EventLoopBuilder::<PlayerEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    let nav_video_id = clean_id.clone();

    // Show the dark window immediately so clicking Play feels instant while WebView2 warms up.
    let window = match WindowBuilder::new()
        .with_title("OuTube Player")
        .with_inner_size(LogicalSize::new(1120.0, 630.0))
        .with_min_inner_size(LogicalSize::new(480.0, 270.0))
        .with_resizable(true)
        .with_visible(true)
        .with_focused(true)
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(err) => {
            crate::logger::warn(format!("Failed to create player window: {err}"));
            return;
        }
    };

    let mut web_context = WebContext::new(Some(data_dir));
    let html_bytes: Cow<'static, [u8]> = Cow::Owned(html.into_bytes());

    // Trim unused WebView2 background services for faster cold start and lower memory.
    const FAST_WEBVIEW_ARGS: &str = "--disable-extensions \
        --disable-background-networking \
        --disable-sync \
        --disable-default-apps \
        --disable-component-update \
        --disable-features=msEdgeSidebarV2,msHubApps,CalculateNativeWinOcclusion \
        --autoplay-policy=no-user-gesture-required";

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_https_scheme(true)
        .with_additional_browser_args(FAST_WEBVIEW_ARGS)
        .with_devtools(false)
        .with_focused(true)
        .with_background_color((0, 0, 0, 255))
        .with_autoplay(true)
        .with_custom_protocol("outube".into(), move |_webview_id, _request| {
            Response::builder()
                .header(CONTENT_TYPE, "text/html; charset=utf-8")
                .body(html_bytes.clone())
                .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"" as &[u8])))
        })
        .with_ipc_handler(move |req| match req.body().as_str() {
            "ended" | "close" => {
                let _ = ipc_proxy.send_event(PlayerEvent::Close);
            }
            "open-browser" => {
                let _ = ipc_proxy.send_event(PlayerEvent::OpenInBrowser);
            }
            _ => {}
        })
        .with_new_window_req_handler(|url, _features| {
            let _ = crate::security::open_official_youtube_url(&url);
            NewWindowResponse::Deny
        })
        .with_url("https://outube.localhost/player.html")
        .build(&window);

    let mut webview_opt = match webview {
        Ok(wv) => Some(wv),
        Err(err) => {
            crate::logger::warn(format!(
                "WebView2 initialization failed ({err}); opening in browser instead"
            ));
            let watch_url = format!("https://www.youtube.com/watch?v={clean_id}");
            let _ = crate::security::open_official_youtube_url(&watch_url);
            return;
        }
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(PlayerEvent::Close) => {
                // Explicitly drop the WebView before exiting so WebView2 tears down cleanly.
                let _ = webview_opt.take();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(PlayerEvent::OpenInBrowser) => {
                let watch_url = format!("https://www.youtube.com/watch?v={nav_video_id}");
                let _ = crate::security::open_official_youtube_url(&watch_url);
                let _ = webview_opt.take();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

#[cfg(not(windows))]
pub fn run_video_player_window(video_id: &str) {
    let watch_url = format!("https://www.youtube.com/watch?v={}", video_id.trim());
    let _ = crate::security::open_official_youtube_url(&watch_url);
}

/// Fast direct-embed HTML: skips the 2-step `iframe_api` + `www-widgetapi.js` waterfall
/// by mounting the official YouTube embed `<iframe>` immediately on frame 1 and
/// listening directly to YouTube's built-in `postMessage` state events.
fn build_player_html(video_id: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="referrer" content="strict-origin-when-cross-origin" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<link rel="preconnect" href="https://www.youtube.com" crossorigin />
<link rel="preconnect" href="https://www.googlevideo.com" crossorigin />
<link rel="preconnect" href="https://i.ytimg.com" crossorigin />
<title>OuTube Player</title>
<style>
  html, body {{
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    background: #000;
    overflow: hidden;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    color: #e4e4e7;
  }}
  #backdrop {{
    position: fixed;
    inset: 0;
    background: #000 url('https://i.ytimg.com/vi/{video_id}/hqdefault.jpg') center/cover no-repeat;
    filter: brightness(0.35) blur(10px);
    transform: scale(1.06);
    pointer-events: none;
    transition: opacity 0.2s ease;
  }}
  #player {{
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    border: 0;
    background: transparent;
  }}
  #fallback {{
    display: none;
    position: fixed;
    inset: 0;
    background: #050507;
    align-items: center;
    justify-content: center;
    flex-direction: column;
    gap: 14px;
    text-align: center;
    padding: 24px;
  }}
  #fallback button {{
    background: #10b981;
    color: #03150e;
    border: none;
    border-radius: 999px;
    padding: 10px 20px;
    font-weight: 600;
    cursor: pointer;
  }}
</style>
</head>
<body>
<div id="backdrop"></div>
<iframe
  id="player"
  src="https://www.youtube.com/embed/{video_id}?autoplay=1&rel=0&playsinline=1&enablejsapi=1&fs=1&modestbranding=1"
  allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share; fullscreen"
  allowfullscreen
></iframe>
<div id="fallback">
  <div id="fallback-msg">This video cannot be embedded here.</div>
  <button onclick="post('open-browser')">Open in Browser</button>
</div>
<script>
  function post(msg) {{
    if (window.ipc && window.ipc.postMessage) {{
      window.ipc.postMessage(msg);
    }}
  }}
  document.addEventListener('keydown', function (e) {{
    if (e.key === 'Escape') post('close');
  }});
  var frame = document.getElementById('player');
  var backdrop = document.getElementById('backdrop');
  var listeningAck = false;
  var tries = 0;

  function sendListening() {{
    if (listeningAck || !frame.contentWindow || tries++ > 40) return;
    try {{
      frame.contentWindow.postMessage(JSON.stringify({{ event: 'listening', id: 1 }}), 'https://www.youtube.com');
      frame.contentWindow.postMessage(JSON.stringify({{
        event: 'command',
        func: 'addEventListener',
        args: ['onStateChange'],
        id: 1
      }}), 'https://www.youtube.com');
    }} catch (_) {{}}
    setTimeout(sendListening, 250);
  }}

  frame.addEventListener('load', function () {{
    if (backdrop) backdrop.style.opacity = '0';
    sendListening();
  }});

  window.addEventListener('message', function (e) {{
    if (e.origin !== 'https://www.youtube.com' && e.origin !== 'https://www.youtube-nocookie.com') return;
    var data;
    try {{
      data = typeof e.data === 'string' ? JSON.parse(e.data) : e.data;
    }} catch (_) {{
      return;
    }}
    if (!data || typeof data !== 'object') return;
    listeningAck = true;

    // YT.PlayerState.ENDED === 0
    if ((data.event === 'onStateChange' && data.info === 0) ||
        (data.event === 'infoDelivery' && data.info && data.info.playerState === 0)) {{
      post('ended');
      return;
    }}

    if (data.event === 'onError' && data.info != null) {{
      var fb = document.getElementById('fallback');
      var msg = document.getElementById('fallback-msg');
      if (data.info === 101 || data.info === 150) {{
        msg.textContent = 'The uploader disabled embedded playback for this video.';
      }} else if (data.info === 153) {{
        msg.textContent = 'YouTube embed player configuration error (153).';
      }} else {{
        msg.textContent = 'Could not play this video in-app (error ' + data.info + ').';
      }}
      fb.style.display = 'flex';
    }}
  }});
</script>
</body>
</html>"#
    )
}
