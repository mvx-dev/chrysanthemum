use serde::Serialize;
use worker::*;

#[derive(Serialize)]
struct HttpResponse {
    status: u16,
    body: String,
}

#[derive(Debug)]
enum HttpStatus {
    BadRequest = 400,
    Unauthorized = 401,
    InternalServerError = 500,
}

struct HttpError {
    status: HttpStatus,
    reason: Error,
}

struct App {}

impl App {
    fn new(req: Request, ctx: RouteContext<()>) -> Self {
        App {}
    }
}

fn log_request(req: &Request) {
    console_log!("[{} - {}]", Date::now().to_string(), req.path())
}

#[event(fetch)]
async fn main(req: Request, env: Env, ctx: Context) -> Result<Response> {
    log_request(&req);

    let router = Router::new();

    router.post_async("/", |req, ctx| async move {
        let mut app = App::new(req, ctx);

        match app.handle_request().await {
            Ok(result) => {
                worker::console_log!(
                    "Response: {}",
                    serde_json::to_string_pretty(&result)
                        .unwrap_or("failed to parse response".into())
                );
                Response::from_json(&result)
            }
            Err(http_err) => {
                worker::console_log!("Error response: {}", http_err.to_string());
                Response::error(http_err.to_string(), http_err.status as u16)
            }
        }
    });

    Response::ok(format!("Hello, World! {:?}", req.headers()))
}
