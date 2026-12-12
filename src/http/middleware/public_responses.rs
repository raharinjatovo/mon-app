use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Retire `Set-Cookie` des réponses que n'importe quel cache partagé a le droit de garder
/// (`Cache-Control: public`) : sinon le cookie de session d'un visiteur serait servi aux suivants.
///
/// Doit être placé AVANT `StartSession` et `PreventRequestForgery` (donc `prepend`), car ce sont eux
/// qui ajoutent les cookies, au retour de la réponse.
#[middleware]
pub async fn strip_cookies_from_public_responses(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    let is_public = response.headers().get_all("cache-control").iter().any(|value| {
        value.to_str().is_ok_and(|value| {
            value
                .split(',')
                .any(|directive| directive.trim().eq_ignore_ascii_case("public"))
        })
    });

    if is_public {
        response.headers_mut().remove("set-cookie");
    }

    response
}
