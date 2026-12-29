//! **A named query that reads a table some named append, prepared write or rule names
//! selects that table's `origin`** (`state-management-spec-15` VB-APPEND,
//! `state-management-spec-16` TF-ROW, `weaver-admin-Spec` section 4), read
//! from the statement's text.
//!
//! Admin links no engine and parses no SQL, so this is a reading, and the
//! state member's proof at open is the final judge (`weaver-state-Spec`
//! section 3): it asks the engine which table and column each result column
//! comes from. A schema whose query the reading admits and the proof refuses
//! lays, then refuses its first load, and a laid schema is never replaced, so
//! the reading leans to refusal: it admits a query only where its first
//! select list holds an item that is the `origin` column by name, or a star
//! over that table itself. The forms only the proof catches are named
//! in the Spec and in the probes both crates' tests read
//! (`weaver-types/tests/fixtures/query-origin-probes.txt`).

/// **The place of the first named query the reading refuses**, if any.
pub(super) fn query_hiding_origin(schema: &weaver_types::SchemaFile) -> Option<usize> {
    let marked: Vec<String> = schema
        .append
        .iter()
        .map(|append| &append.table)
        .chain(schema.write.iter().map(|write| &write.table))
        .chain(schema.rule.iter().map(|rule| &rule.table))
        .map(|table| table.to_ascii_lowercase())
        .collect();
    if marked.is_empty() {
        return None;
    }
    schema
        .query
        .iter()
        .position(|query| hides_origin(&query.sql, &marked))
}

/// **The place of the first named query that reads a hidden table**, or its
/// search index, if any (`weaver-types-Spec` section 2.1, a table's
/// `access`). The state member's proof refuses it at open, and a laid schema
/// is never replaced, so the lay refuses it first.
pub(super) fn query_reading_hidden(schema: &weaver_types::SchemaFile) -> Option<usize> {
    let hidden: Vec<String> = schema
        .table
        .iter()
        .filter(|table| !schema.access(&table.name).reads())
        .flat_map(|table| {
            let index = table.search.as_ref().map(|search| &search.name);
            std::iter::once(&table.name).chain(index)
        })
        .map(|name| name.to_ascii_lowercase())
        .collect();
    if hidden.is_empty() {
        return None;
    }
    schema.query.iter().position(|query| {
        let tokens = sql_tokens(&query.sql);
        read_tables(&tokens)
            .iter()
            .any(|read| read.table == UNREAD || hidden.contains(&read.table))
            || in_names(&tokens).any(|name| hidden.iter().any(|held| held == name))
    })
}

/// The name standing after each `IN`, which names a table where no list is
/// written (`id IN ledger`), a schema's name before it passed over.
fn in_names(tokens: &[String]) -> impl Iterator<Item = &str> {
    tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| *token == "in")
        .filter_map(|(at, _)| {
            let qualified = tokens.get(at + 2).is_some_and(|token| token == ".");
            tokens.get(at + if qualified { 3 } else { 1 })
        })
        .map(|token| ident(token))
}

/// **Whether the statement reads one of `marked`, the tables whose rows carry
/// an origin from an append or a rule, and its first select list
/// selects that table's `origin` by no item the reading can see.**
pub(super) fn hides_origin(sql: &str, marked: &[String]) -> bool {
    let tokens = sql_tokens(sql);
    let reads = read_tables(&tokens);
    let items = first_select_items(&tokens);
    reads
        .iter()
        .filter(|read| marked.contains(&read.table))
        .any(|read| !items.iter().any(|item| item_selects(item, read, &reads)))
}

/// A token: a word (lowercased, a quoted identifier keeping a leading `"` so
/// no quoted name reads as a keyword), one punctuation character, or `'` for
/// a whole string literal.
fn sql_tokens(sql: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut word = c.to_ascii_lowercase().to_string();
                while let Some(&next) = chars.peek() {
                    if !(next.is_ascii_alphanumeric() || next == '_') {
                        break;
                    }
                    word.push(next.to_ascii_lowercase());
                    chars.next();
                }
                tokens.push(word);
            }
            '"' | '`' | '[' => {
                let close = if c == '[' { ']' } else { c };
                let word: String = chars.by_ref().take_while(|&next| next != close).collect();
                tokens.push(format!("\"{}", word.to_ascii_lowercase()));
            }
            '\'' => {
                chars
                    .by_ref()
                    .take_while(|&next| next != '\'')
                    .for_each(drop);
                tokens.push("'".into());
            }
            '-' if chars.peek() == Some(&'-') => {
                chars
                    .by_ref()
                    .take_while(|&next| next != '\n')
                    .for_each(drop);
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = ' ';
                for next in chars.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            c if c.is_whitespace() => {}
            c => tokens.push(c.to_string()),
        }
    }
    tokens
}

/// A name as the engine reads it: a quoted identifier's text, or the word.
fn ident(token: &str) -> &str {
    token.strip_prefix('"').unwrap_or(token)
}

/// Whether the token is a name: a word that is no keyword the reading uses,
/// or a quoted identifier.
fn is_name(token: &str) -> bool {
    token.starts_with('"')
        || (token
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && !KEYWORDS.contains(&token))
}

/// The keywords that end a table's alias, a `FROM` list or a select list.
const KEYWORDS: &[&str] = &[
    "select",
    "from",
    "where",
    "group",
    "order",
    "limit",
    "having",
    "window",
    "union",
    "intersect",
    "except",
    "join",
    "on",
    "using",
    "inner",
    "left",
    "right",
    "cross",
    "natural",
    "full",
    "outer",
    "as",
    "with",
    "recursive",
    "values",
    "returning",
    "offset",
    "indexed",
    "not",
    "distinct",
    "all",
];

/// The token a string literal leaves, its text dropped.
const UNREAD: &str = "'";

/// One table the statement reads: its name, whether it stands in the first
/// select's own `FROM` (so a `*` there takes its columns), and the alias it
/// is read under.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Read {
    table: String,
    direct: bool,
    alias: Option<String>,
}

/// What an open parenthesis holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paren {
    /// Tables, as `FROM (ledger)` or `FROM (a JOIN b)` hold them.
    Tables,
    /// A statement of its own, a subquery or a common table expression.
    Statement,
    /// An expression or a function's arguments.
    Expression,
}

/// **Every table the statement reads**: each name standing where a `FROM`
/// list or a `JOIN` names a table, a parenthesised one included, with its
/// alias, and not a name a `WITH` clause binds, which a `FROM` naming it
/// reads instead of a table.
fn read_tables(tokens: &[String]) -> Vec<Read> {
    let ctes = cte_names(tokens);
    let mut reads = Vec::new();
    let mut stack: Vec<Paren> = Vec::new();
    let mut in_from = vec![false];
    let mut compound = false;
    let mut expect_table = false;
    let starts_statement = |at: usize| {
        matches!(
            tokens.get(at).map(String::as_str),
            Some("select" | "with" | "values")
        )
    };
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index].as_str();
        let direct = !compound && stack.iter().all(|paren| *paren == Paren::Tables);
        if expect_table {
            expect_table = false;
            if token == "(" {
                let paren = if starts_statement(index + 1) {
                    Paren::Statement
                } else {
                    expect_table = true;
                    Paren::Tables
                };
                stack.push(paren);
                in_from.push(paren == Paren::Tables);
                index += 1;
                continue;
            }
            // The engine takes a string where a table's name is due, and the
            // tokens drop a string's text, so it stands as a table unread.
            if token == UNREAD {
                reads.push(Read {
                    table: UNREAD.to_string(),
                    direct: false,
                    alias: None,
                });
                index += 1;
                continue;
            }
            if is_name(token) {
                let mut table = ident(token).to_string();
                let mut next = index + 1;
                // A schema-qualified name is never a common table expression:
                // the engine looks a qualified name up in that schema alone,
                // so `main.ledger` reads the table under a `ledger` CTE too.
                let mut qualified = false;
                if tokens.get(next).map(String::as_str) == Some(".")
                    && tokens.get(next + 1).is_some_and(|t| is_name(t))
                {
                    table = ident(&tokens[next + 1]).to_string();
                    next += 2;
                    qualified = true;
                }
                if tokens.get(next).map(String::as_str) == Some("(") {
                    // A table-valued function: its arguments are an
                    // expression, read by the walk.
                    index = next;
                    continue;
                }
                let alias = match tokens.get(next).map(String::as_str) {
                    Some("as") => tokens.get(next + 1).filter(|t| is_name(t)).map(|t| {
                        next += 2;
                        ident(t).to_string()
                    }),
                    Some(t) if is_name(t) => {
                        next += 1;
                        Some(ident(t).to_string())
                    }
                    _ => None,
                };
                if qualified || !ctes.contains(&table) {
                    reads.push(Read {
                        table,
                        direct,
                        alias,
                    });
                }
                index = next;
                continue;
            }
        }
        let depth = stack.len();
        match token {
            "(" => {
                let paren = if starts_statement(index + 1) {
                    Paren::Statement
                } else {
                    Paren::Expression
                };
                stack.push(paren);
                in_from.push(false);
            }
            ")" => {
                stack.pop();
                in_from.pop();
                if in_from.is_empty() {
                    in_from.push(false);
                }
            }
            // `IS DISTINCT FROM` compares two values and names no table.
            "from" if index > 0 && tokens[index - 1] == "distinct" => {}
            "from" | "join" => {
                in_from[depth] = true;
                expect_table = true;
            }
            "," if in_from[depth] => expect_table = true,
            "union" | "intersect" | "except" => {
                in_from[depth] = false;
                if depth == 0 {
                    compound = true;
                }
            }
            "select" | "where" | "group" | "order" | "limit" | "having" | "window" | "values"
            | "returning" => in_from[depth] = false,
            _ => {}
        }
        index += 1;
    }
    reads
}

/// The names a `WITH` clause binds: a name after `WITH`, `RECURSIVE` or a
/// comma, followed by `AS (` or by its column list and then `AS (`.
fn cte_names(tokens: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if index == 0
            || !matches!(tokens[index - 1].as_str(), "with" | "recursive" | ",")
            || !is_name(token)
        {
            continue;
        }
        let mut next = index + 1;
        if tokens.get(next).map(String::as_str) == Some("(") {
            match tokens[next..].iter().position(|t| t == ")") {
                Some(close) => next += close + 1,
                None => continue,
            }
        }
        if tokens.get(next).map(String::as_str) == Some("as")
            && tokens.get(next + 1).map(String::as_str) == Some("(")
        {
            names.push(ident(token).to_string());
        }
    }
    names
}

/// **The items of the statement's first select list**, the one the engine
/// names its result columns by: the first `SELECT` outside every
/// parenthesis, a `WITH` clause's bodies being inside theirs, up to its
/// `FROM` or the clause after it, split at its own commas, each without a
/// trailing alias.
fn first_select_items(tokens: &[String]) -> Vec<Vec<String>> {
    let mut depth = 0usize;
    let mut start = None;
    for (index, token) in tokens.iter().enumerate() {
        match token.as_str() {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            "select" if depth == 0 => {
                start = Some(index + 1);
                break;
            }
            _ => {}
        }
    }
    let Some(mut index) = start else {
        return Vec::new();
    };
    while matches!(
        tokens.get(index).map(String::as_str),
        Some("distinct" | "all")
    ) {
        index += 1;
    }
    let mut items = vec![Vec::new()];
    let mut depth = 0usize;
    for token in &tokens[index..] {
        match token.as_str() {
            "(" => depth += 1,
            ")" if depth == 0 => break,
            ")" => depth -= 1,
            "from" | "where" | "group" | "order" | "limit" | "having" | "window" | "union"
            | "intersect" | "except"
                if depth == 0 =>
            {
                break;
            }
            "," if depth == 0 => {
                items.push(Vec::new());
                continue;
            }
            _ => {}
        }
        items
            .last_mut()
            .expect("one item stands")
            .push(token.clone());
    }
    items.into_iter().map(without_alias).collect()
}

/// An item with its trailing alias, `AS a` or a bare `a`, taken off where
/// what stands before it is a column or a star.
fn without_alias(mut item: Vec<String>) -> Vec<String> {
    let n = item.len();
    if n >= 3 && item[n - 2] == "as" && is_name(&item[n - 1]) {
        item.truncate(n - 2);
    } else if n == 2 && is_name(&item[0]) && is_name(&item[1]) {
        item.truncate(1);
    } else if n == 4 && item[1] == "." && is_name(&item[3]) {
        item.truncate(3);
    }
    item
}

/// **Whether one item selects the read table's `origin`**: the column
/// `origin` by name, bare or under a qualifier that is the table, its alias
/// or a name no read binds (a subquery's or a common table expression's,
/// whose columns the proof alone follows); or a star, bare or under the
/// table's name or alias, over the table read in the first select's own
/// `FROM`.
fn item_selects(item: &[String], read: &Read, reads: &[Read]) -> bool {
    let names_read =
        |qualifier: &str| qualifier == read.table || read.alias.as_deref() == Some(qualifier);
    let binds_another = |qualifier: &str| {
        reads.iter().any(|other| {
            other.table != read.table
                && (other.table == qualifier || other.alias.as_deref() == Some(qualifier))
        })
    };
    match item {
        [column] if ident(column) == "origin" => true,
        [star] if star == "*" => read.direct,
        [qualifier, dot, column] if dot == "." && is_name(qualifier) => {
            let qualifier = ident(qualifier);
            if column == "*" {
                read.direct && names_read(qualifier)
            } else {
                ident(column) == "origin" && (names_read(qualifier) || !binds_another(qualifier))
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
