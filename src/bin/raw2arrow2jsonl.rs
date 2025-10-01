use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use arrow::array::Array;
use arrow::array::ArrowPrimitiveType;
use arrow::array::PrimitiveArray;
use arrow::array::PrimitiveBuilder;

use arrow::record_batch::RecordBatch;

use arrow::datatypes::DataType;
use arrow::datatypes::Field;
use arrow::datatypes::Fields;
use arrow::datatypes::Schema;
use arrow::datatypes::SchemaRef;

use arrow::datatypes::Float32Type;
use arrow::datatypes::Int32Type;
use arrow::datatypes::Int64Type;

use rs_arrow2jsons::arrow2stdout;

fn bin2float_le(bin: [u8; 4]) -> f32 {
    f32::from_le_bytes(bin)
}

fn bin2int_le(bin: [u8; 4]) -> i32 {
    i32::from_le_bytes(bin)
}

fn bin2long_le(bin: [u8; 8]) -> i64 {
    i64::from_le_bytes(bin)
}

fn rdr2bin<R, const N: usize>(mut rdr: R) -> impl Iterator<Item = Result<[u8; N], io::Error>>
where
    R: io::BufRead,
{
    let mut buf: [u8; N] = [0; N];
    std::iter::from_fn(move || match rdr.read_exact(&mut buf) {
        Ok(_) => Some(Ok(buf)),
        Err(e) => match e.kind() {
            io::ErrorKind::UnexpectedEof => None,
            _ => Some(Err(e)),
        },
    })
}

fn primitives2array<I, T>(input: I) -> Result<PrimitiveArray<T>, io::Error>
where
    I: Iterator<Item = Result<T::Native, io::Error>>,
    T: ArrowPrimitiveType,
{
    let mut bldr = PrimitiveBuilder::new();
    for rt in input {
        let t: T::Native = rt?;
        bldr.append_value(t);
    }
    Ok(bldr.finish())
}

fn typed2arc<T>(arr: PrimitiveArray<T>) -> Arc<dyn Array>
where
    T: ArrowPrimitiveType,
{
    Arc::new(arr)
}

fn name2path_new(parent: PathBuf, ext: String) -> impl Fn(&str) -> PathBuf {
    move |colname: &str| parent.join(colname).with_extension(&ext)
}

fn name2file_new(
    parent: PathBuf,
    ext: String,
) -> impl Fn(&str) -> Result<std::fs::File, io::Error> {
    let name2path = name2path_new(parent, ext);
    move |colname: &str| {
        let pat = name2path(colname);
        std::fs::File::open(pat)
    }
}

fn rdr2ints2arc<R>(rdr: R) -> Result<Arc<dyn Array>, io::Error>
where
    R: io::BufRead,
{
    primitives2array(rdr2bin(rdr).map(|r| r.map(bin2int_le))).map(typed2arc::<Int32Type>)
}

fn rdr2longs2arc<R>(rdr: R) -> Result<Arc<dyn Array>, io::Error>
where
    R: io::BufRead,
{
    primitives2array(rdr2bin(rdr).map(|r| r.map(bin2long_le))).map(typed2arc::<Int64Type>)
}

fn rdr2floats2arc<R>(rdr: R) -> Result<Arc<dyn Array>, io::Error>
where
    R: io::BufRead,
{
    primitives2array(rdr2bin(rdr).map(|r| r.map(bin2float_le))).map(typed2arc::<Float32Type>)
}

fn file2array(f: std::fs::File, dtyp: &DataType) -> Result<Arc<dyn Array>, io::Error> {
    let br = io::BufReader::new(f);
    match dtyp {
        DataType::Int32 => rdr2ints2arc(br),
        DataType::Int64 => rdr2longs2arc(br),
        DataType::Float32 => rdr2floats2arc(br),
        _ => Err(io::Error::other("unsupported type")),
    }
}

fn schema2batch<F>(schema: SchemaRef, name2file: F) -> Result<RecordBatch, io::Error>
where
    F: Fn(&str) -> Result<std::fs::File, io::Error>,
{
    let fields: &Fields = &schema.fields;
    let colsz: usize = fields.len();
    let cols: Vec<Arc<dyn Array>> =
        fields
            .iter()
            .try_fold(Vec::with_capacity(colsz), |mut state, next| {
                let fname: &str = next.name();
                let dtyp: &DataType = next.data_type();
                name2file(fname).and_then(|f: std::fs::File| {
                    let arr: Arc<_> = file2array(f, dtyp)?;
                    state.push(arr);
                    Ok(state)
                })
            })?;
    RecordBatch::try_new(schema, cols).map_err(io::Error::other)
}

fn sample_schema() -> Schema {
    Schema::new(vec![
        Field::new("timestamp", DataType::Int64, false),
        Field::new("status", DataType::Int32, false),
        Field::new("value", DataType::Float32, false),
    ])
}

fn env2parent_dir() -> Result<String, io::Error> {
    std::env::var("ENV_PARENT_DIR").map_err(io::Error::other)
}

fn env2dat_ext() -> Result<String, io::Error> {
    std::env::var("ENV_DAT_EXT").map_err(io::Error::other)
}

fn sub() -> Result<(), io::Error> {
    let sch: Schema = sample_schema();
    let parent = env2parent_dir()?;
    let dat_ext = env2dat_ext()?;

    let name2file = name2file_new(parent.into(), dat_ext);
    let b: RecordBatch = schema2batch(sch.into(), name2file)?;

    arrow2stdout(vec![Ok(b)].into_iter())?;
    Ok(())
}

fn main() -> ExitCode {
    match sub() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
