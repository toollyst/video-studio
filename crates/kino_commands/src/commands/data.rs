use kino_document::{Change, Data, DataId, Piece, Place, Swap, range};

use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, there};

define! {
    /// Makes a record for data that is too big for a text, such as the points of a model. Its
    /// pieces are files, and they are there before.
    Command "data.create" => create, Edit, Quick, ["큰 자료 만들기", "Make data"],
    Create {
        /// The new data.
        id: DataId = new,
        /// What it is called.
        name: Called,
        /// What sort of data it is.
        mime: Option<String> => ["\"application/octet-stream\""],
        /// So many bytes are never torn apart, like the 12 of a point.
        item: Option<u32> => ["12"],
        /// After so many bytes comes something of the same kind. At most 255.
        word: Option<u32> => ["12"],
        /// The pieces, which are all of it one after another.
        parts: Vec<Piece> => [
            r#"[{"hash":"2fc5d97a1a5f779f72036bc4c09f6d95c2e902d6f390cc00bce6b685a97db6f4","bytes":13,"full":12}]"#,
        ],
    }

    /// Puts other pieces in the places of some, one after another. Whatever is done at once, like
    /// one stroke, is one step.
    Command "data.swap" => swap, Edit, Quick, ["큰 자료의 조각 바꾸기", "Swap pieces of data"],
    SwapPieces {
        /// The data.
        data: DataId,
        /// What is at an index now and what will be there. Only at the end there can be nothing.
        swaps: Vec<Swap> => [
            r#"[{"index":0,"from":{"hash":"2fc5d97a1a5f779f72036bc4c09f6d95c2e902d6f390cc00bce6b685a97db6f4","bytes":13,"full":12},"to":{"hash":"c52e6cf3be167d9581359ed1c852b487ccc55d5dbb3c0bf9d343c420d060e42d","bytes":25,"full":24}}]"#,
            r#"[{"index":1,"to":{"hash":"c52e6cf3be167d9581359ed1c852b487ccc55d5dbb3c0bf9d343c420d060e42d","bytes":25,"full":24}}]"#,
        ],
    }

    /// Takes the record away. Its pieces stay, so that this can be taken back.
    Command "data.delete" => delete, Delete, Quick, ["큰 자료 지우기", "Delete data"],
    DeleteData {
        /// The data.
        data: DataId,
    }
}

fn create(work: &mut Work, args: Create) -> Done {
    let usual = Data::default();
    let data = Data {
        id: args.id,
        name: args.name.some()?,
        mime: args.mime.unwrap_or(usual.mime),
        item: args.item.unwrap_or(usual.item),
        word: args.word.unwrap_or(usual.word),
        parts: args.parts,
        ..Data::default()
    };
    within(range::word(data.word))?;
    within(range::item(&data.parts, data.item))?;
    work.create(Place::Data(args.id), &data)
}

fn swap(work: &mut Work, SwapPieces { data: id, swaps }: SwapPieces) -> Done {
    let data = there(work.project.data.get(&id), "data", id)?;
    if swaps.is_empty() {
        return Err(Refusal::bad("\"swaps\" should not be empty"));
    }
    for swap in &swaps {
        // Otherwise one that is spelled wrong would take something away.
        if let Some(name) = swap.unknown.keys().next() {
            return Err(Refusal::bad(format!("\"{name}\" is not known here")));
        }
        within(range::item(swap.to.as_slice(), data.item))?;
    }
    let at = Place::Data(id);
    work.change(Change::Parts { at, swaps })
}

fn delete(work: &mut Work, DeleteData { data: id }: DeleteData) -> Done {
    there(work.project.data.get(&id), "data", id)?;
    work.delete(Place::Data(id))
}
