//! Songs: which song a .als belongs to, from the way projects are filed on disk.
//!
//! The SONG FOLDER carries the identity, not the file name: "electro downtmepo - Fit/Old/
//! Paris v8.als" is the song "Fit". Inside a song folder, files under old / olddies /
//! backup are superseded versions; the files left directly in it are the active ones, and
//! active files with genuinely different names (radio edit, dub version...) are separate
//! songs, called variants. Archiving is decided in the app only, never from a folder name.
//!
//! Ported from the prototype (`apf/catalog.py` and the grouping of `apf/indexer.py`).

mod board;
mod difflib;
mod group;
mod names;
mod style;
mod suggest;

pub use board::{
    BOARD_DIR, Board, CheckInput, Item, auto_checks, board_dir, card_picture, image_size, is_cover, kind_of,
    list_board, list_board_labeled, list_dir_board, other_song_prefixes,
};
pub use difflib::SequenceMatcher;
pub use group::{Derived, FileIn, Grouping, OneSong, Placed, group, group_opts, group_with, song_dir_known, song_dir_of, audio_song_dir, looks_like_export};
pub use names::{
    FolderName, Rules, artist_for, ascii_low, clean_component, is_name_style_word, is_project_dir, is_version_dir, parse_folder_name, strip_project_suffix,
    pretty_stem, similarity, split_processed, status_hint,
};
pub use style::{HEARD_MIN, heard_genres, heard_style, is_style_name, known_styles, named_style, aliases, set_aliases_off, StyleVocab, StyleData, StyleOption, StyleSong, canon, deduce, deduce_with_examples};
pub use suggest::{
    Audio, Candidate, MP3_DIR, Newest, Reason, STAGES, best_stage, signature, stage_evidence, temoin_candidates, temoin_candidates_owned, own_dirs,
};
