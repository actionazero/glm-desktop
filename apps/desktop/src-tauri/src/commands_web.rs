//! Commandes Tauri : web (recherche + lecture de page).

use tauri::State;

use crate::state::AppState;
use crate::web::{self, FetchedPage, SearchResult};

#[tauri::command]
pub async fn web_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResult>, String> {
    web::search(&state, &query, 8, false, None).await
}

#[tauri::command]
pub async fn web_fetch(state: State<'_, AppState>, url: String) -> Result<FetchedPage, String> {
    web::fetch_page(&state, &url).await
}
