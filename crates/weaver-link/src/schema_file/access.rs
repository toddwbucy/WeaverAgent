//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! **What a running agent may do to a table, and its prepared writes**
//! (Spec 6.4; WeaverAgent's `weaver-types-Spec` section 2.1, judged as its
//! `config/schema/parse.rs` judges it at [`super::SCHEMA_FILE_READ_AT`]):
//! a table's `access` is one of four words, and `[[write]]` names one row's
//! add, change or remove on one table. The person who lays the schema states
//! both, the agent's state member holds them, and nothing a running agent
//! does changes them. They bind the running agent and no install.
//!
//! A write carries no SQL. Nothing asks the agent for one yet, so a page
//! says what the file declares and no more.

use super::{
    ColumnType, Refused, SchemaFile, Table, Word, about_of, fixed, join, name_of, only, refused,
    required_string, table_at,
};
use toml::Value as Toml;

/// The most prepared writes a file declares.
pub const WRITES_BOUND: usize = 32;

/// **The three columns an add and a change fill themselves**, each a
/// required `text` column of the write's table that no write takes.
pub const FILLED: [&str; 3] = ["turn", "at", "origin"];

/// **What a running agent may do to a table.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Open,
    Adds,
    Read,
    Hidden,
}

impl Access {
    pub const ALL: [Access; 4] = [Access::Open, Access::Adds, Access::Read, Access::Hidden];

    pub fn as_str(self) -> &'static str {
        match self {
            Access::Open => "open",
            Access::Adds => "adds",
            Access::Read => "read",
            Access::Hidden => "hidden",
        }
    }

    pub fn parse(text: &str) -> Option<Access> {
        Access::ALL.into_iter().find(|a| a.as_str() == text)
    }

    /// Whether an append, a rule or an adding write may name the table.
    pub fn adds(self) -> bool {
        matches!(self, Access::Open | Access::Adds)
    }

    /// Whether a named query may read the table.
    pub fn reads(self) -> bool {
        self != Access::Hidden
    }

    /// **The word, said**, as a page shows it beside its table.
    pub fn said(self) -> &'static str {
        match self {
            Access::Open => "open: the running agent may add, change, remove and read its rows",
            Access::Adds => "adds: the running agent may add rows and read them",
            Access::Read => "read only: the running agent may read its rows and writes none",
            Access::Hidden => "hidden: no query reads its rows, and the running agent writes none",
        }
    }
}

/// **What a prepared write does to its one row.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Add,
    Change,
    Remove,
}

impl Does {
    pub const ALL: [Does; 3] = [Does::Add, Does::Change, Does::Remove];

    pub fn as_str(self) -> &'static str {
        match self {
            Does::Add => "add",
            Does::Change => "change",
            Does::Remove => "remove",
        }
    }

    pub fn parse(text: &str) -> Option<Does> {
        Does::ALL.into_iter().find(|d| d.as_str() == text)
    }
}

/// **A prepared write**: its action, one declared table, and the columns
/// its caller hands over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub name: String,
    pub about: Option<String>,
    pub does: Does,
    pub table: String,
    pub takes: Vec<String>,
}

impl Write {
    /// Whether a table of this `access` takes the write.
    fn admitted(&self, access: Access) -> bool {
        match self.does {
            Does::Add => access.adds(),
            Does::Change | Does::Remove => access == Access::Open,
        }
    }

    /// **The write, said** on the parts' lists.
    pub fn said(&self) -> String {
        let does = match self.does {
            Does::Add => "adds one row to",
            Does::Change => "changes one row of",
            Does::Remove => "removes one row of",
        };
        // An add may take nothing, where the store assigns the key and the
        // agent fills every other required column.
        let given = if self.takes.is_empty() {
            String::new()
        } else {
            format!(", given {}", self.takes.join(", "))
        };
        format!("{does} {}{given}", self.table)
    }
}

impl SchemaFile {
    /// **What a running agent may do to the table `name`**: its `access`,
    /// and where the file states none, `adds` if the same file lays an
    /// append or a rule for it and `read` if not. A prepared write gives no
    /// such leave. A name no table has is hidden.
    pub fn access(&self, name: &str) -> Access {
        let Some(table) = self.table(name) else {
            return Access::Hidden;
        };
        table.access.unwrap_or_else(|| {
            if fixed::shape(name).is_none() && (self.appended(name) || self.ruled(name)) {
                Access::Adds
            } else {
                Access::Read
            }
        })
    }

    /// Whether some prepared write names the table `name`.
    pub fn written(&self, name: &str) -> bool {
        self.writes.iter().any(|w| w.table == name)
    }

    /// **Whether a row of the table `name` holds an `origin` the agent
    /// computes**, where some append or some prepared write names it: every
    /// row an install lays there holds `operator`
    /// ([`super::fixed_rows::judge_saved`]). No install lays a rule's table.
    pub fn marks_origin(&self, name: &str) -> bool {
        self.appended(name) || self.written(name)
    }

    /// **Whether a running agent's rows land in the table `name`**, so a
    /// query that reads it selects its `origin`.
    pub fn takes_rows(&self, name: &str) -> bool {
        self.marks_origin(name) || self.ruled(name)
    }
}

/// **A table's `access`**, none where the file states none.
pub(super) fn access_of(table: &toml::Table, at: &str) -> Result<Option<Access>, Refused> {
    match table.get("access") {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .and_then(Access::parse)
            .map(Some)
            .ok_or_else(|| {
                refused(
                    Word::BadValue,
                    join(at, "access"),
                    "is open, adds, read or hidden",
                )
            }),
    }
}

/// **One `[[write]]`**, in the agent's order: its members, its name, what it
/// does, its table, each column it takes, then what the action needs of the
/// table and of the columns taken.
pub(super) fn write_of(
    value: &Toml,
    at: &str,
    tables: &[Table],
    taken: &dyn Fn(&str) -> bool,
) -> Result<Write, Refused> {
    let w = table_at(value, at)?;
    only(w, at, &["name", "about", "does", "table", "takes"])?;
    let name = name_of(w, at)?;
    if taken(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "names a query, an append or a write an earlier one names",
        ));
    }
    let about = about_of(w, &join(at, "about"))?;
    let does = Does::parse(&required_string(w, at, "does")?)
        .ok_or_else(|| refused(Word::BadValue, join(at, "does"), "is add, change or remove"))?;
    let table_name = required_string(w, at, "table")?;
    let bad_table = |why: String| refused(Word::BadValue, join(at, "table"), why);
    let Some(table) = tables.iter().find(|t| t.name == table_name) else {
        return Err(bad_table("names a table the file declares".into()));
    };
    if fixed::shape(&table.name).is_some() {
        return Err(bad_table(
            "names no fixed table: a running agent never changes its own vocabulary, rules, tools, settings, routes or queries".into(),
        ));
    }
    if let Some(search) = &table.search {
        return Err(bad_table(format!(
            "names a table with no search index, and {} carries {}",
            table.name, search.name
        )));
    }
    let takes_at = join(at, "takes");
    let list = match w.get("takes") {
        None => return Err(refused(Word::MissingField, takes_at, "is required")),
        Some(Toml::Array(items)) => items,
        Some(_) => return Err(refused(Word::BadValue, takes_at, "is a list")),
    };
    let mut takes: Vec<String> = Vec::new();
    for (m, each) in list.iter().enumerate() {
        let bad = |why: String| refused(Word::BadValue, format!("{takes_at}.{m}"), why);
        let Some(column) = each.as_str().and_then(|name| table.column(name)) else {
            return Err(bad(format!("names a column of the table {}", table.name)));
        };
        if FILLED.contains(&column.name.as_str()) {
            return Err(bad(format!(
                "names none of {}, which the agent fills itself",
                FILLED.join(", ")
            )));
        }
        if !matches!(column.column_type, ColumnType::Text | ColumnType::Integer) {
            return Err(bad("names a text or an integer column".into()));
        }
        if takes.contains(&column.name) {
            return Err(bad("names a column the write takes already".into()));
        }
        takes.push(column.name.clone());
    }
    if let Some(lacks) = FILLED.iter().find(|name| {
        table.key.holds(name)
            || !table
                .column(name)
                .is_some_and(|c| c.required && c.column_type == ColumnType::Text)
    }) {
        return Err(bad_table(format!(
            "names a table with the required text column {lacks} outside its key, which the agent fills"
        )));
    }
    if let Some(why) = misfit(does, table, &takes) {
        return Err(refused(Word::BadValue, takes_at, why));
    }
    Ok(Write {
        name,
        about,
        does,
        table: table.name.clone(),
        takes,
    })
}

/// Why `takes` is not what the action needs of `table`, where it is not.
fn misfit(does: Does, table: &Table, takes: &[String]) -> Option<String> {
    let key = table.key.columns();
    let whole_key = key.iter().all(|k| takes.contains(k));
    match does {
        Does::Add => {
            let assigned = table
                .key
                .one()
                .filter(|k| {
                    table
                        .column(k)
                        .is_some_and(|c| c.column_type == ColumnType::Integer)
                })
                .map(str::to_owned);
            if let Some(k) = assigned.as_ref().filter(|k| takes.contains(k)) {
                return Some(format!("leaves out {k}, the key, which the store assigns"));
            }
            table
                .columns
                .iter()
                .find(|c| {
                    c.required
                        && !FILLED.contains(&c.name.as_str())
                        && assigned.as_ref() != Some(&c.name)
                        && !takes.contains(&c.name)
                })
                .map(|c| {
                    format!(
                        "holds {}, since an add takes the key and every required column",
                        c.name
                    )
                })
        }
        Does::Change => (!whole_key || takes.len() <= key.len()).then(|| {
            format!(
                "holds the whole key, {}, and one column more at least",
                table.key
            )
        }),
        Does::Remove => (!whole_key || takes.len() != key.len())
            .then(|| format!("holds the whole key, {}, and nothing else", table.key)),
    }
}

/// **Every append, write and rule stays inside its table's `access`**, and
/// no fixed table is one a running agent writes. Judged on the whole file,
/// since a table that states no `access` is read by what the file lays for
/// it.
pub(super) fn judge(file: &SchemaFile) -> Result<(), Refused> {
    let table_refused = |list: &str, n: usize, why: String| {
        Err(refused(Word::BadValue, format!("{list}.{n}.table"), why))
    };
    for (n, table) in file.tables.iter().enumerate() {
        if fixed::shape(&table.name).is_some() && file.access(&table.name).adds() {
            return Err(refused(
                Word::BadValue,
                format!("table.{n}.access"),
                format!("is read or hidden for {}, a fixed table", table.name),
            ));
        }
    }
    let takes_none = |name: &str| {
        format!(
            "names a table that takes a running agent's rows, and {name}'s access is {}",
            file.access(name).as_str()
        )
    };
    for (n, append) in file.appends.iter().enumerate() {
        if !file.access(&append.table).adds() {
            return table_refused("append", n, takes_none(&append.table));
        }
    }
    for (n, write) in file.writes.iter().enumerate() {
        let access = file.access(&write.table);
        if !write.admitted(access) {
            return table_refused(
                "write",
                n,
                format!(
                    "names a table whose access takes a {}, and {}'s is {}",
                    write.does.as_str(),
                    write.table,
                    access.as_str()
                ),
            );
        }
    }
    for (n, rule) in file.rules.iter().enumerate() {
        if !file.access(&rule.table).adds() {
            return table_refused("rule", n, takes_none(&rule.table));
        }
        if file.written(&rule.table) {
            return table_refused(
                "rule",
                n,
                "names no table a prepared write names: a rule's rows are its own".into(),
            );
        }
    }
    Ok(())
}
