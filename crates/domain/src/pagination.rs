use serde::{Deserialize, Serialize};

/// Server-side pagination request. Lists are always paginated and sorted on
/// the server; the UI never receives an unbounded collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PageRequest {
    pub limit: u32,
    /// Opaque cursor from the previous page.
    pub cursor: Option<String>,
    pub sort: Option<SortSpec>,
    /// Debounced free-text search.
    pub query: Option<String>,
}

impl PageRequest {
    pub const DEFAULT_LIMIT: u32 = 50;
    pub const MAX_LIMIT: u32 = 200;

    pub fn new() -> Self {
        Self {
            limit: Self::DEFAULT_LIMIT,
            ..Self::default()
        }
    }

    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = limit;
        self
    }

    /// Clamps untrusted input before it reaches the database.
    pub fn sanitized(&self) -> Self {
        Self {
            limit: self.limit.clamp(1, Self::MAX_LIMIT),
            cursor: self.cursor.clone().filter(|c| c.len() <= 512),
            sort: self.sort.clone(),
            query: self
                .query
                .clone()
                .map(|q| q.trim().chars().take(200).collect())
                .filter(|q: &String| !q.is_empty()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortSpec {
    /// Must be validated against an allow-list by the repository.
    pub field: String,
    pub direction: SortDirection,
}

impl SortSpec {
    pub fn asc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            direction: SortDirection::Asc,
        }
    }

    pub fn desc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            direction: SortDirection::Desc,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    /// Present only when a cheap count was requested.
    pub total: Option<i64>,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, next_cursor: Option<String>) -> Self {
        Self {
            items,
            next_cursor,
            total: None,
        }
    }

    pub fn with_total(mut self, total: i64) -> Self {
        self.total = Some(total);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(f).collect(),
            next_cursor: self.next_cursor,
            total: self.total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_clamped() {
        assert_eq!(PageRequest::default().sanitized().limit, 1);
        assert_eq!(PageRequest::new().sanitized().limit, 50);
        assert_eq!(PageRequest::new().with_limit(10_000).sanitized().limit, 200);
    }

    #[test]
    fn query_is_trimmed_and_capped() {
        let req = PageRequest {
            query: Some(format!("  {}  ", "x".repeat(500))),
            ..PageRequest::new()
        }
        .sanitized();
        assert_eq!(req.query.as_ref().map(|q| q.len()), Some(200));
    }
}
