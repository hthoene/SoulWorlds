//! The items of files from elsewhere, in the form this server writes.

use std::collections::HashMap;

use soulkit_server::sdk::ItemStack;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulworlds_core::carried::{Form, Goods as Known, Stored};

use super::outfit::Goods;

/// So many are remembered: players of one server often have the same.
const MOST: usize = 4096;
/// Larger ones would take much room and are hardly the same twice.
const LARGEST: usize = 4096;

/// What the server has said about items, by their version and form.
pub type Seen = HashMap<(i32, Form), Option<Form>>;

/// Asks the server for each item once.
#[derive(Debug)]
pub struct Stock<'a> {
    goods: &'a Goods,
    seen: &'a mut Seen,
}

impl<'a> Stock<'a> {
    pub const fn new(goods: &'a Goods, seen: &'a mut Seen) -> Self {
        Self { goods, seen }
    }

    fn ask(&self, version: i32, form: &Form) -> Option<Form> {
        let form = match form {
            Form::Plain(id) if self.goods.is_current(version) => {
                return self.goods.has(id).then(|| Form::Plain(id.clone()));
            }
            Form::Plain(id) => {
                let mut one = Compound::new();
                one.insert("id", Nbt::String(id.to_string()));
                one.insert("count", Nbt::Int(1));
                one.to_bytes().into()
            }
            Form::Whole(form) => form.clone(),
        };
        let stack = self.goods.read(version, &form)?;
        let id = stack.kind().ok()?.name().ok()?;
        // So that it can lie with others of its kind.
        let is_plain = ItemStack::of(&id, 1).ok()?.same(&stack).ok()?;
        if is_plain && self.goods.has(&id) {
            return Some(Form::Plain(id.into()));
        }
        Some(Form::Whole(stack.to_nbt().ok()?.into()))
    }
}

impl Known for Stock<'_> {
    fn version(&self) -> i32 {
        self.goods.version()
    }

    fn renew(&mut self, item: &Stored) -> Option<Form> {
        let key = (item.version, item.form.clone());
        if let Some(known) = self.seen.get(&key) {
            return known.clone();
        }
        let form = self.ask(item.version, &item.form);
        let is_small = !matches!(&item.form, Form::Whole(form) if form.len() > LARGEST);
        if is_small {
            if self.seen.len() >= MOST {
                self.seen.clear();
            }
            self.seen.insert(key, form.clone());
        }
        form
    }
}
