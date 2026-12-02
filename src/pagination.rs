//! Pure-Rust pagination types shared across SSR, APIs, and database queries.

use serde::{Deserialize, Serialize};

/// Default page size when none is specified.
pub const DEFAULT_PAGE_SIZE: u32 = 50;
/// Maximum allowed page size to protect memory and query latency.
pub const MAX_PAGE_SIZE: u32 = 200;

/// Offset-based pagination request parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct PageRequest {
    /// 1-based page number (clamped to `>= 1`).
    #[serde(default = "default_page")]
    pub page: u32,
    /// Items per page (clamped to `1..=MAX_PAGE_SIZE`).
    #[serde(default = "default_per_page")]
    pub per_page: u32,
}

const fn default_page() -> u32 {
    1
}

const fn default_per_page() -> u32 {
    DEFAULT_PAGE_SIZE
}

impl Default for PageRequest {
    fn default() -> Self {
        Self {
            page: 1,
            per_page: DEFAULT_PAGE_SIZE,
        }
    }
}

impl PageRequest {
    /// Returns the normalized 1-based page number.
    #[must_use]
    pub fn normalized_page(&self) -> u32 {
        self.page.max(1)
    }

    /// Returns the normalized page size in `1..=MAX_PAGE_SIZE`.
    #[must_use]
    pub fn normalized_per_page(&self) -> u32 {
        self.per_page.clamp(1, MAX_PAGE_SIZE)
    }

    /// Returns the SQL `LIMIT` value.
    #[must_use]
    pub fn limit(&self) -> i64 {
        i64::from(self.normalized_per_page())
    }

    /// Returns the SQL `OFFSET` value.
    #[must_use]
    pub fn offset(&self) -> i64 {
        i64::from(self.normalized_page() - 1) * self.limit()
    }
}

/// Paginated collection envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    /// Items in the current page.
    pub items: Vec<T>,
    /// Current 1-based page number.
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total matching items across all pages.
    pub total: u64,
    /// Whether another page follows.
    pub has_more: bool,
}

impl<T> Page<T> {
    /// Builds a [`Page`] from items, request, and total count.
    #[must_use]
    pub fn new(items: Vec<T>, req: PageRequest, total: u64) -> Self {
        let page = req.normalized_page();
        let per_page = req.normalized_per_page();
        let shown = u64::from(page).saturating_mul(u64::from(per_page));
        Self {
            items,
            page,
            per_page,
            total,
            has_more: shown < total,
        }
    }
}
