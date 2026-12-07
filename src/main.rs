mod ai_promo_radar;
mod models;
mod movie_finder;
mod outside_lens;
mod sources;

use ai_promo_radar::{AiPromoCache, AiPromoResponse};
use axum::{
    extract::{Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect},
    routing::{get, post},
    Json, Router,
};
use models::{SearchQuery, SearchResponse, SimilarRequest, SimilarResponse};
use movie_finder::{
    MovieDetailQuery, MovieDetailResponse, MovieFinderCache, MovieSearchRequest,
    MovieSearchResponse,
};
use outside_lens::{OutsideLensCache, OutsideLensResponse};
use reqwest::Client;
use serde::Deserialize;
use std::net::SocketAddr;
use std::time::Duration;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

const PORTFOLIO_HTML: &str = include_str!("../static/portfolio.html");
const OYUN_BULUCU_HTML: &str = include_str!("../static/index.html");
const CAD_STUDIO_HTML: &str = include_str!("../static/cad_studio.html");
const OUTSIDE_LENS_HTML: &str = include_str!("../static/outside_lens.html");
const AI_PROMO_RADAR_HTML: &str = include_str!("../static/ai_promo_radar.html");
const RAINMETER_STUDIO_HTML: &str = include_str!("../static/rainmeter_studio.html");
const GOOGLEBOOK_OS_HTML: &str = include_str!("../static/googlebook_os.html");
const ORNATA_LIGHT_HTML: &str = include_str!("../static/ornata_light.html");
const CINESCOUT_HTML: &str = include_str!("../static/cinescout.html");
const TERCIH_ROBOTU_HTML: &str = include_str!("../static/tercih_robotu.html");
const DISPLAY_TINKER_HTML: &str = include_str!("../static/display_tinker.html");

#[derive(Clone)]
struct AppState {
    client: Client,
    outside_lens_cache: OutsideLensCache,
    ai_promo_cache: AiPromoCache,
    movie_finder_cache: MovieFinderCache,
}

#[derive(Deserialize)]
struct RefreshParams {
    refresh: Option<u8>,
}

#[derive(Deserialize)]
struct CesniProxyQuery {
    url: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "senkron_tech=info".into()),
        )
        .init();

    let client = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .timeout(Duration::from_secs(10))
        .build()
        .expect("HTTP istemcisi oluşturulamadı");

    // Optional CLI mode: `senkron-tech --cli <arama>`
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 && args[1] == "--cli" {
        let query_str = args[2..].join(" ");
        println!("🔍 Aranıyor: '{}' ...", query_str);
        let req = SearchQuery {
            query: query_str,
            tags: vec![],
            platforms: vec![],
            stores: vec![],
            price_mode: "all".into(),
            max_price_usd: None,
            languages: vec![],
            include_unknown_lang: true,
            include_niche_news: true,
            custom_feeds: vec![],
            sort_by: "relevance".into(),
        };
        let resp = sources::run_aggregated_search(&client, &req).await;
        println!(
            "\n✅ {} sonuç bulundu ({} ms):\n",
            resp.filtered_count, resp.elapsed_ms
        );
        for s in &resp.sources {
            println!(
                "  [{}] {}: {} sonuç ({} ms)",
                if s.ok { "OK" } else { "ERR" },
                s.name,
                s.count,
                s.elapsed_ms
            );
        }
        println!("\n--- İLK 20 OYUN ---");
        for (i, g) in resp.results.iter().take(20).enumerate() {
            let en = match g.has_english {
                Some(true) => "EN:✓",
                Some(false) => "EN:✗",
                None => "EN:?",
            };
            println!(
                "{:2}. {} | {} | {} | {} | {}",
                i + 1,
                g.title,
                g.store,
                g.price_display,
                en,
                g.url
            );
        }
        return;
    }

    let state = AppState {
        client,
        outside_lens_cache: OutsideLensCache::new(),
        ai_promo_cache: AiPromoCache::new(),
        movie_finder_cache: MovieFinderCache::new(),
    };

    let app = Router::new()
        .route("/", get(serve_portfolio))
        .route("/oyun-bulucu", get(serve_oyun_bulucu))
        .route("/oyun-bulucu/", get(serve_oyun_bulucu))
        .route("/cinescout", get(serve_cinescout))
        .route("/cinescout/", get(serve_cinescout))
        .route("/movie-finder", get(redirect_movie_finder))
        .route("/movie-finder/", get(redirect_movie_finder))
        .route("/cad-studio", get(serve_cad_studio))
        .route("/cad-studio/", get(serve_cad_studio))
        .route("/outside-lens", get(serve_outside_lens))
        .route("/outside-lens/", get(serve_outside_lens))
        .route("/ai-promo-radar", get(serve_ai_promo_radar))
        .route("/ai-promo-radar/", get(serve_ai_promo_radar))
        .route("/rainmeter-studio", get(serve_rainmeter_studio))
        .route("/rainmeter-studio/", get(serve_rainmeter_studio))
        .route("/googlebook-os", get(serve_googlebook_os))
        .route("/googlebook-os/", get(serve_googlebook_os))
        .route("/ornata-light", get(serve_ornata_light))
        .route("/ornata-light/", get(serve_ornata_light))
        .route("/tercih-robotu", get(serve_tercih_robotu))
        .route("/tercih-robotu/", get(serve_tercih_robotu))
        .route("/tercihlab", get(redirect_tercihlab))
        .route("/tercihlab/", get(redirect_tercihlab))
        .route("/displaytinker", get(serve_display_tinker))
        .route("/displaytinker/", get(serve_display_tinker))
        .route("/cesni", get(redirect_cesni))
        .nest_service(
            "/cesni/",
            ServeDir::new("static/cesni").append_index_html_on_directories(true),
        )
        .route("/api/cesni/proxy", get(api_cesni_proxy))
        .route("/api/search", post(api_search))
        .route("/api/similar", post(api_similar))
        .route("/api/movies/search", post(api_movie_search))
        .route("/api/movies/detail", get(api_movie_detail))
        .route("/api/outside-lens", get(api_outside_lens))
        .route("/api/ai-promo-radar", get(api_ai_promo_radar))
        .route("/api/health", get(api_health))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let env_port = std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok());
    let (ip, port) = match env_port {
        Some(p) => ([0, 0, 0, 0], p),
        None => ([127, 0, 0, 1], 3847),
    };

    let addr = SocketAddr::from((ip, port));
    println!("====================================================");
    println!("  🌐 SENKRON.TECH (Rust) başlatıldı!");
    println!("  🏠 Ana Sayfa:      http://{}", addr);
    println!("  🎮 Oyun Bulucu:    http://{}/oyun-bulucu/", addr);
    println!("  🎬 CineScout:      http://{}/cinescout/", addr);
    println!("  🧊 CAD Studio:     http://{}/cad-studio/", addr);
    println!("  🌐 Outside Lens:   http://{}/outside-lens/", addr);
    println!("  📡 AI Promo Radar: http://{}/ai-promo-radar/", addr);
    println!("  🎨 Rainmeter:      http://{}/rainmeter-studio/", addr);
    println!("  💻 Googlebook OS:  http://{}/googlebook-os/", addr);
    println!("  ⌨️ OrnataLight:    http://{}/ornata-light/", addr);
    println!("  🎓 Tercih Robotu:  http://{}/tercih-robotu/", addr);
    println!("  🖥️ DisplayTinker:  http://{}/displaytinker/", addr);
    println!("  🍲 Çeşni / Chesni: http://{}/cesni/", addr);
    println!("====================================================");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Port bağlanamadı");

    axum::serve(listener, app)
        .await
        .expect("Sunucu hatası");
}

async fn serve_portfolio() -> Html<&'static str> {
    Html(PORTFOLIO_HTML)
}

async fn serve_oyun_bulucu() -> Html<&'static str> {
    Html(OYUN_BULUCU_HTML)
}

async fn serve_cad_studio() -> Html<&'static str> {
    Html(CAD_STUDIO_HTML)
}

async fn serve_outside_lens() -> Html<&'static str> {
    Html(OUTSIDE_LENS_HTML)
}

async fn serve_ai_promo_radar() -> Html<&'static str> {
    Html(AI_PROMO_RADAR_HTML)
}

async fn serve_rainmeter_studio() -> Html<&'static str> {
    Html(RAINMETER_STUDIO_HTML)
}

async fn serve_googlebook_os() -> Html<&'static str> {
    Html(GOOGLEBOOK_OS_HTML)
}

async fn serve_cinescout() -> Html<&'static str> {
    Html(CINESCOUT_HTML)
}

async fn redirect_movie_finder() -> Redirect {
    Redirect::permanent("/cinescout/")
}

async fn api_movie_search(
    State(state): State<AppState>,
    Json(payload): Json<MovieSearchRequest>,
) -> Json<MovieSearchResponse> {
    let resp = state
        .movie_finder_cache
        .search(&state.client, &payload)
        .await;
    Json(resp)
}

async fn api_movie_detail(
    State(state): State<AppState>,
    Query(params): Query<MovieDetailQuery>,
) -> Result<Json<MovieDetailResponse>, (StatusCode, Json<serde_json::Value>)> {
    state
        .movie_finder_cache
        .detail(&state.client, &params)
        .await
        .map(Json)
        .map_err(|err| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": err })),
            )
        })
}

async fn serve_ornata_light() -> Html<&'static str> {
    Html(ORNATA_LIGHT_HTML)
}

async fn serve_tercih_robotu() -> Html<&'static str> {
    Html(TERCIH_ROBOTU_HTML)
}

async fn redirect_tercihlab() -> Redirect {
    Redirect::permanent("/tercih-robotu/")
}

async fn serve_display_tinker() -> Html<&'static str> {
    Html(DISPLAY_TINKER_HTML)
}

async fn redirect_cesni() -> Redirect {
    Redirect::permanent("/cesni/")
}

fn is_blocked_proxy_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h == "0.0.0.0"
        || h == "::1"
        || h == "[::1]"
        || h.ends_with(".local")
        || h.ends_with(".internal")
    {
        return true;
    }

    let bare = h.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_private()
                    || v4.is_loopback()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.is_multicast()
            }
            std::net::IpAddr::V6(v6) => {
                let seg0 = v6.segments()[0];
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (seg0 & 0xfe00) == 0xfc00
                    || (seg0 & 0xffc0) == 0xfe80
            }
        };
    }

    h.starts_with("127.")
        || h.starts_with("10.")
        || h.starts_with("192.168.")
        || h.starts_with("169.254.")
}

async fn api_cesni_proxy(
    State(state): State<AppState>,
    Query(params): Query<CesniProxyQuery>,
) -> impl IntoResponse {
    let parsed = match reqwest::Url::parse(params.url.trim()) {
        Ok(u) => u,
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid url").into_response(),
    };

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return (StatusCode::BAD_REQUEST, "invalid scheme").into_response();
    }

    let Some(host) = parsed.host_str() else {
        return (StatusCode::BAD_REQUEST, "missing host").into_response();
    };
    if is_blocked_proxy_host(host) {
        return (StatusCode::BAD_REQUEST, "blocked host").into_response();
    }

    let resp = match state
        .client
        .get(parsed)
        .header(header::ACCEPT_LANGUAGE, "tr-TR,tr;q=0.9,en;q=0.8")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return (StatusCode::BAD_GATEWAY, format!("upstream error: {e}")).into_response();
        }
    };

    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type_str = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/plain; charset=utf-8")
        .to_string();
    let content_type = HeaderValue::from_str(&content_type_str)
        .unwrap_or_else(|_| HeaderValue::from_static("text/plain; charset=utf-8"));

    if let Some(len) = resp.content_length() {
        if len > 2_500_000 {
            return (StatusCode::PAYLOAD_TOO_LARGE, "response too large").into_response();
        }
    }

    let bytes = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => {
            return (StatusCode::BAD_GATEWAY, format!("read error: {e}")).into_response();
        }
    };

    if bytes.len() > 2_500_000 {
        return (StatusCode::PAYLOAD_TOO_LARGE, "response too large").into_response();
    }

    (status, [(header::CONTENT_TYPE, content_type)], bytes).into_response()
}

async fn api_outside_lens(
    State(state): State<AppState>,
    Query(params): Query<RefreshParams>,
) -> Json<OutsideLensResponse> {
    let force = params.refresh.unwrap_or(0) == 1;
    let resp = state.outside_lens_cache.get_or_fetch(&state.client, force).await;
    Json(resp)
}

async fn api_ai_promo_radar(
    State(state): State<AppState>,
    Query(params): Query<RefreshParams>,
) -> Json<AiPromoResponse> {
    let force = params.refresh.unwrap_or(0) == 1;
    let resp = state.ai_promo_cache.get_or_fetch(&state.client, force).await;
    Json(resp)
}

async fn api_health() -> &'static str {
    "ok"
}

async fn api_search(
    State(state): State<AppState>,
    Json(payload): Json<SearchQuery>,
) -> Json<SearchResponse> {
    let resp = sources::run_aggregated_search(&state.client, &payload).await;
    Json(resp)
}

async fn api_similar(
    State(state): State<AppState>,
    Json(payload): Json<SimilarRequest>,
) -> Json<SimilarResponse> {
    let resp = sources::find_similar_games(&state.client, &payload).await;
    Json(resp)
}
