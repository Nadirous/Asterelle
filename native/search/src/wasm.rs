use crate::{Entry, Note, search};
use std::cell::RefCell;

#[derive(Default)]
struct SearchState {
    input: Vec<u8>,
    entries: Vec<Entry>,
    results: Vec<u32>,
}

thread_local! {
    static STATE: RefCell<SearchState> = RefCell::new(SearchState::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve_input(bytes: usize) -> *mut u8 {
    STATE.with_borrow_mut(|state| {
        state.input.resize(bytes, 0);
        state.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn build_index() -> bool {
    STATE.with_borrow_mut(|state| {
        let notes = serde_json::from_slice::<Vec<Note>>(&state.input);
        state.input = Vec::new();
        let Ok(notes) = notes else {
            state.entries.clear();
            return false;
        };
        state.entries = notes.into_iter().map(Entry::from).collect();
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn match_notes() -> usize {
    STATE.with_borrow_mut(|state| {
        let hits = match std::str::from_utf8(&state.input) {
            Ok(query) => search(&state.entries, query),
            Err(_) => Vec::new(),
        };
        state.results.clear();
        state.results.extend(
            hits.into_iter()
                .flat_map(|hit| [hit.index as u32, hit.score as u32]),
        );
        state.results.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn result_pointer() -> *const u32 {
    STATE.with_borrow(|state| state.results.as_ptr())
}
