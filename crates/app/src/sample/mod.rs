//! Made-up data, so the screens have something to show until the real data
//! comes: `lists` until #7.

mod lists;

use crate::model::Data;

pub fn data() -> Data {
    Data {
        lists: lists::lists(),
        scheduled: lists::scheduled(),
        apps: lists::apps(),
    }
}
