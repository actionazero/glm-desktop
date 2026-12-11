//! Commandes Tauri : web (recherche + lecture de page).

use tauri::State;

use crate::secrets;
use crate::state::AppState;
use crate::web::{self, FetchedPage, SearchResult};

#[tauri::command]
pub async fn web_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResult>, String> {
    let searxng = state
        .db
        .get_setting("integrations.searxngUrl")
        .ok()
        .flatten();
    let tavily = secrets::load("integration-tavily")?;
    let brave = secrets::load("integration-brave")?;
    web::search(
        &query,
        searxng.as_deref(),
        tavily.as_deref(),
        brave.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn web_fetch(url: String) -> Result<FetchedPage, String> {
    web::fetch_page(&url).await
}
