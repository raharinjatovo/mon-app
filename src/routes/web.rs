use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, registrations, sessions, videos, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.post("/logout", sessions::destroy);

        route.get("/videos/create", videos::create);
        route
            .post("/videos", videos::store)
            .middleware(Throttle::per_hour(10).bucket("video-uploads"));
        route.get("/videos/{video:public_id}", videos::show);
    });

    route.fallback(async || laravel::abort(404));
}
