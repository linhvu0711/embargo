//! Made-up data, so the screens have something to show until the real data
//! comes: `running` until #6, `lists` until #7.

pub mod lists;
pub mod running;

use crate::model::Data;

pub fn data() -> Data {
    let mut data = Data {
        lists: lists::lists(),
        scheduled: lists::scheduled(),
        apps: lists::apps(),
        ..Data::default()
    };
    running::start(&mut data);
    data
}
