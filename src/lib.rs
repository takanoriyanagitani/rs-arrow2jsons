pub use arrow;

use std::io;

use io::Write;

use arrow::record_batch::RecordBatch;

use arrow::json::LineDelimitedWriter;

pub fn write_all<I, W>(batch: I, mut wtr: LineDelimitedWriter<W>) -> Result<W, io::Error>
where
    I: Iterator<Item = Result<RecordBatch, io::Error>>,
    W: Write,
{
    for rbat in batch {
        let bat: RecordBatch = rbat?;
        wtr.write(&bat).map_err(io::Error::other)?;
    }
    wtr.finish().map_err(io::Error::other)?;
    Ok(wtr.into_inner())
}

pub fn arrow2stdout<I>(batch: I) -> Result<(), io::Error>
where
    I: Iterator<Item = Result<RecordBatch, io::Error>>,
{
    let o = io::stdout().lock();
    let ldw = LineDelimitedWriter::new(o);
    let mut wrote = write_all(batch, ldw)?;
    wrote.flush()?;
    Ok(())
}
