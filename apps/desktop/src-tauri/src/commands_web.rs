//! Commandes Tauri : web (recherche + lecture de page).

use crate::web::{self, FetchedPage, SearchResult};

#[tauri::command]
pub async fn web_search(query: String) -> Result<Vec<SearchResult>, String> {
    web::search(&query).await
}

#[tauri::command]
pub async fn web_fetch(url: String) -> Result<FetchedPage, String> {
    web::fetch_page(&url).await
}
