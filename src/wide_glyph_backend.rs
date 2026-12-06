//! Crossterm backend that positions the cursor for wide emoji.
//!
//! ratatui-crossterm 0.1.2 records the cursor at the *start* of each cell and
//! skips `MoveTo` when the next update is at `x + 1`. After a width-2 emoji the
//! terminal cursor is already at `x + 2`. The buffer diff then emits the emoji's
//! trailing cell (variation selector U+FE0F, common in the emoji picker) at
//! `x + 1` without a move, so that write lands one column late. Everything after
//! it on the row shifts, including the picker's accent-colored border. The next
//! frame's diff still thinks those columns are blank, so the violet fragments
//! stay in the chat until something else paints over them.
//!
//! Upstream fixed the cursor math on ratatui main (not in the 0.1.2 release we
//! pin). Drawing one cell per `CrosstermBackend::draw` call forces a `MoveTo`
//! for every update, which is the same outcome.

use std::io::{self, Write};

use ratatui::{
    backend::{Backend, ClearType, CrosstermBackend, WindowSize},
    buffer::Cell,
    layout::{Position, Size},
};

pub type AppBackend = WideGlyphBackend<std::io::Stdout>;

/// [`CrosstermBackend`] that does not assume a one-column cursor advance.
pub struct WideGlyphBackend<W: Write> {
    inner: CrosstermBackend<W>,
}

impl<W: Write> WideGlyphBackend<W> {
    pub fn new(writer: W) -> Self {
        Self {
            inner: CrosstermBackend::new(writer),
        }
    }
}

impl<W: Write> Write for WideGlyphBackend<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Write::flush(&mut self.inner)
    }
}

impl<W: Write> Backend for WideGlyphBackend<W> {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        for (x, y, cell) in content {
            // A fresh draw() starts with no remembered cursor, so the inner
            // backend emits MoveTo for this cell instead of assuming it sits
            // one column after the previous glyph.
            self.inner.draw(std::iter::once((x, y, cell)))?;
        }
        Ok(())
    }

    fn append_lines(&mut self, n: u16) -> io::Result<()> {
        self.inner.append_lines(n)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        self.inner.size()
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vs16_emoji_moves_cursor_before_the_trailing_cell() {
        let mut writer = Vec::new();
        let mut backend = WideGlyphBackend::new(&mut writer);
        let emoji = Cell::new("❤\u{fe0f}");
        let trailing = Cell::new(" ");
        let next = Cell::new("│");
        backend
            .draw([(0, 0, &emoji), (1, 0, &trailing), (2, 0, &next)].into_iter())
            .unwrap();

        let output = String::from_utf8(writer).unwrap();
        // MoveTo is 1-based: column 1 (the trailing cell) is CUP row 1, col 2.
        let trail = output
            .find("\u{1b}[1;2H")
            .expect("trailing cell must be addressed explicitly");
        let border = output
            .find("\u{1b}[1;3H")
            .expect("cell after the emoji must be addressed explicitly");
        assert!(trail < border);
    }
}
