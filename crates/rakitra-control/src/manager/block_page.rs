// SPDX-License-Identifier: AGPL-3.0-only
//! The page that visitors of an application see when they are blocked (OP-08, W13).

use std::path::PathBuf;

use rakitra_client::BlockPagePreview;
use rakitra_proxy::{Logo, preview_block_page};
use rakitra_rules::AppConfig;
use sha2::{Digest, Sha256};

use super::{Manager, Outcome, Refusal};

impl Manager {
    /// Makes an application use an uploaded image, and tells where it has to be written. Its name
    /// depends on its content, so that a rollback also finds the previous one.
    pub(super) fn use_logo(&self, app: &mut AppConfig, logo: &str) -> Outcome<(PathBuf, Logo)> {
        let logo = Logo::from_base64(logo).map_err(Refusal::Invalid)?;
        let hash = Sha256::digest(&logo.bytes);
        let hash: String = hash.iter().take(6).map(|b| format!("{b:02x}")).collect();
        let name = format!("{}-{hash}.{}", app.name, logo.extension);
        let path = self.data_folder("block")?.join(name);
        app.block_page.logo = Some(path.clone());
        Ok((path, logo))
    }

    /// The page as visitors would see it.
    pub fn preview_block_page(&self, preview: &BlockPagePreview) -> Outcome<Vec<u8>> {
        let settings = &preview.settings;
        let problems = settings.problems();
        if !problems.is_empty() {
            return Err(Refusal::Invalid(problems.join("\n")));
        }
        let logo = match (&preview.logo, &settings.logo) {
            (Some(logo), _) => Some(Logo::from_base64(logo)),
            (None, Some(path)) => Some(Logo::read(path)),
            (None, None) => None,
        };
        let logo = logo.transpose().map_err(Refusal::Invalid)?;
        Ok(preview_block_page(settings, logo.as_ref()).to_vec())
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::accounts::tests::Panel;

    /// The beginning of a PNG file, in base64.
    const PNG: &str = "iVBORw0KGgo=";

    #[tokio::test]
    async fn a_logo_is_checked_and_older_ones_stay_for_a_rollback() {
        let panel = Panel::start().await;
        let admin = panel.first_admin().await.cookie;
        let detail = panel.get("/apps/shop", &admin).await.body;
        let change = |logo: &str| {
            let revision = &detail["revision"];
            json!({ "settings": detail["settings"], "revision": revision, "logo": logo })
        };
        // Not an image: nobody can read other files of the server this way.
        let refused = panel.post("/apps/shop", &admin, change("cm9vdDp4")).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
        let done = panel.post("/apps/shop", &admin, change(PNG)).await;
        assert_eq!(done.body["applied"], true, "{}", done.body);
        let now = panel.get("/apps/shop", &admin).await.body;
        let first = now["settings"]["block_page"]["logo"].as_str().unwrap();
        assert!(first.contains("/block/shop-") && first.ends_with(".png"));

        let next = json!({ "settings": now["settings"], "logo": "/9j/4AA=" });
        let done = panel.post("/apps/shop", &admin, next).await;
        assert_eq!(done.body["applied"], true, "{}", done.body);
        assert!(std::fs::exists(first).unwrap());
    }
}
