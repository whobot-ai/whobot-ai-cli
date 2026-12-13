use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

fn database() -> Result<File> {
    let path = std::env::var_os("WHOBOT_PHONE_DB")
        .map(PathBuf::from)
        .unwrap_or(crate::install::asset("phone.dat")?);
    File::open(path)
        .context("需要 phone.dat，请运行 whobot-ai setup phone，源码版运行 scripts/phone-data.sh")
}
fn lookup(prefix: u32) -> Result<Option<(String, String, String)>> {
    let mut file = database()?;
    let mut row = [0; 9];
    file.read_exact(&mut row[..8])?;
    let start = u32::from_le_bytes(row[4..8].try_into()?) as u64;
    let len = file.metadata()?.len();
    ensure!(
        start >= 8 && start <= len && (len - start).is_multiple_of(9),
        "invalid database"
    );
    let (mut lo, mut hi) = (0, (len - start) / 9);
    while lo < hi {
        let mid = (lo + hi) / 2;
        file.seek(SeekFrom::Start(start + mid * 9))?;
        file.read_exact(&mut row)?;
        let n = u32::from_le_bytes(row[..4].try_into()?);
        if n < prefix {
            lo = mid + 1;
            continue;
        }
        if n > prefix {
            hi = mid;
            continue;
        }
        let offset = u32::from_le_bytes(row[4..8].try_into()?) as u64;
        file.seek(SeekFrom::Start(offset))?;
        let mut buf = [0; 256];
        file.read_exact(&mut buf)?;
        let record = std::str::from_utf8(buf.split(|&b| b == 0).next().unwrap())?;
        let mut fields = record.split('|');
        let operator = [
            "未知",
            "中国移动",
            "中国联通",
            "中国电信",
            "电信虚拟运营商",
            "联通虚拟运营商",
            "移动虚拟运营商",
            "中国广电",
            "广电虚拟运营商",
        ]
        .get(row[8] as usize)
        .context("unknown operator")?;
        return Ok(Some((
            fields.next().context("province")?.into(),
            fields.next().context("city")?.into(),
            operator.to_string(),
        )));
    }
    Ok(None)
}
pub fn query(raw: &str, region: &str) -> Result<serde_json::Value> {
    ensure!(
        raw.chars()
            .all(|c| c.is_ascii_digit() || "+- ()".contains(c)),
        "请输入有效号码"
    );
    // Avoid initializing the global international metadata for known CN prefixes.
    let compact: String = raw.chars().filter(|c| !"- ()".contains(*c)).collect();
    let national = compact.strip_prefix("+86").or_else(|| {
        region
            .eq_ignore_ascii_case("CN")
            .then_some(compact.as_str())
    });
    if let Some(digits) = national
        .filter(|s| s.len() == 11 && s.starts_with('1') && s.bytes().all(|b| b.is_ascii_digit()))
        && let Some(location) = lookup(digits[..7].parse()?)?
    {
        return Ok(record(
            &format!("+86{digits}"),
            "CN",
            86,
            "Mobile",
            Some(location),
        ));
    }
    let n = phonenumber::parse(Some(region.to_ascii_uppercase().parse()?), raw)?;
    ensure!(phonenumber::is_valid(&n), "号码格式无效");
    let id = n
        .country()
        .id()
        .map(|x| format!("{x:?}"))
        .unwrap_or_default();
    let number = n.format().mode(phonenumber::Mode::E164).to_string();
    let location = if id == "CN" && number.len() == 14 && number.starts_with("+861") {
        lookup(number[3..10].parse()?)?
    } else {
        None
    };
    let kind = format!("{:?}", n.number_type(&phonenumber::metadata::DATABASE));
    Ok(record(&number, &id, n.country().code(), &kind, location))
}
fn record(
    number: &str,
    id: &str,
    code: u16,
    kind: &str,
    location: Option<(String, String, String)>,
) -> serde_json::Value {
    let country = match id {
        "CN" => "中国",
        "US" => "美国",
        "GB" => "英国",
        "JP" => "日本",
        "CA" => "加拿大",
        "HK" => "中国香港",
        "TW" => "中国台湾",
        "SG" => "新加坡",
        "DE" => "德国",
        "FR" => "法国",
        "AU" => "澳大利亚",
        _ => id,
    };
    json!({"number":number,"region":id,"country":country,"calling_code":code,"type":kind,"province":location.as_ref().map(|x|&x.0),"city":location.as_ref().map(|x|&x.1),"prefix_carrier":location.as_ref().map(|x|&x.2)})
}

use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    io::{self, Write},
    path::Path,
};
#[derive(clap::Args)]
pub struct Options {
    /// A number or batch, validate, normalize, dedup, stats, mask
    action: String,
    /// UTF-8 CSV with header, or - for stdin
    file: Option<PathBuf>,
    #[arg(long, default_value = "CN")]
    region: String,
    #[arg(long)]
    json: bool,
    /// Phone column name
    #[arg(long)]
    column: Option<String>,
    #[arg(short, long)]
    output: Option<PathBuf>,
}

fn normalized(raw: &str, region: phonenumber::country::Id) -> Option<String> {
    if !raw
        .chars()
        .all(|c| c.is_ascii_digit() || "+- ()".contains(c))
    {
        return None;
    }
    let n = phonenumber::parse(Some(region), raw).ok()?;
    phonenumber::is_valid(&n).then(|| n.format().mode(phonenumber::Mode::E164).to_string())
}
fn mask(n: Option<&str>) -> String {
    match n {
        Some(n) if n.starts_with("+86") && n.len() == 14 => format!("{}****{}", &n[3..6], &n[10..]),
        Some(n) if n.len() >= 9 => format!("{}****{}", &n[..3], &n[n.len() - 3..]),
        _ => "****".into(),
    }
}
const FIELDS: [&str; 7] = [
    "region",
    "country",
    "calling_code",
    "type",
    "province",
    "city",
    "prefix_carrier",
];
pub fn run(opt: Options) -> Result<()> {
    let mode = opt.action.as_str();
    if !matches!(
        mode,
        "batch" | "validate" | "normalize" | "dedup" | "stats" | "mask"
    ) {
        ensure!(
            opt.file.is_none() && opt.output.is_none() && opt.column.is_none(),
            "单号查询不接受文件参数"
        );
        let d = query(mode, &opt.region)?;
        if opt.json {
            println!("{d}")
        } else {
            let get = |k: &str| d[k].as_str().unwrap_or("");
            println!("{}  {}  {}", get("number"), get("country"), get("type"));
            if !d["province"].is_null() {
                println!(
                    "归属地  {} {}\n号段运营商  {}（携号转网后可能不同）",
                    get("province"),
                    get("city"),
                    get("prefix_carrier")
                );
            }
        }
        return Ok(());
    }
    let region = opt
        .region
        .to_ascii_uppercase()
        .parse::<phonenumber::country::Id>()?;
    let path = opt.file.context("请指定 CSV 路径或 -")?;
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        Box::new(File::open(path)?)
    };
    let mut reader = csv::Reader::from_reader(input);
    let headers = reader.headers()?.clone();
    let matches: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| match &opt.column {
            Some(c) => c == h,
            None => matches!(
                h.trim().to_lowercase().as_str(),
                "phone" | "mobile" | "tel" | "手机号" | "手机" | "手机号码" | "电话" | "号码"
            ),
        })
        .collect();
    ensure!(matches.len() == 1, "请用 --column 指定唯一的手机号列");
    let index = matches[0].0;
    let mut keys = headers.iter().map(str::to_string).collect::<Vec<_>>();
    if mode == "stats" {
        keys = ["region", "province", "city", "prefix_carrier", "count"]
            .map(String::from)
            .to_vec();
    }
    if matches!(mode, "batch" | "validate" | "normalize") {
        keys.extend(["valid".to_string(), "e164".to_string()]);
    }
    if mode == "batch" {
        keys.extend(FIELDS.map(String::from));
    }
    ensure!(
        keys.iter().collect::<HashSet<_>>().len() == keys.len(),
        "列名重复或与结果字段冲突"
    );
    let mut tmp = opt
        .output
        .as_ref()
        .map(|p| {
            tempfile::NamedTempFile::new_in(
                p.parent()
                    .filter(|x| !x.as_os_str().is_empty())
                    .unwrap_or(Path::new(".")),
            )
        })
        .transpose()?;
    {
        let mut out: Box<dyn Write> = match &mut tmp {
            Some(f) => Box::new(f.as_file_mut()),
            None => Box::new(io::stdout().lock()),
        };
        let mut csv = csv::WriterBuilder::new()
            .quote_style(if opt.json {
                csv::QuoteStyle::Never
            } else {
                csv::QuoteStyle::Necessary
            })
            .from_writer(&mut out);
        if !opt.json {
            csv.write_record(&keys)?;
        }
        let mut emit = |row: Vec<String>| -> Result<()> {
            if opt.json {
                let mut obj = keys
                    .iter()
                    .cloned()
                    .zip(row.into_iter().map(Value::from))
                    .collect::<serde_json::Map<_, _>>();
                if matches!(mode, "batch" | "validate" | "normalize") {
                    obj.insert("valid".into(), Value::Bool(obj["valid"] == "true"));
                }
                if mode == "stats" {
                    obj.insert(
                        "count".into(),
                        json!(obj["count"].as_str().unwrap().parse::<usize>()?),
                    );
                }
                // Single-field JSON Lines bypasses CSV quoting below.
                csv.write_record([Value::Object(obj).to_string()])?;
            } else {
                csv.write_record(row)?;
            }
            Ok(())
        };
        let mut seen = HashSet::new();
        let mut stats = BTreeMap::<[String; 4], usize>::new();
        for row in reader.records() {
            let row = row?;
            let raw = row[index].trim();
            let norm = normalized(raw, region);
            let mut cols = row.iter().map(str::to_string).collect::<Vec<_>>();
            match mode {
                "dedup" => {
                    if let Some(n) = norm
                        && !seen.insert(n)
                    {
                        continue;
                    }
                }
                "mask" => cols[index] = mask(norm.as_deref()),
                _ => {
                    let valid = norm.is_some();
                    let mut info = Value::Null;
                    if matches!(mode, "batch" | "stats")
                        && let Some(n) = &norm
                    {
                        info = query(n, &opt.region)?;
                    }
                    let field = |k: &str| match &info[k] {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => String::new(),
                    };
                    if mode == "stats" {
                        let mut key = ["region", "province", "city", "prefix_carrier"].map(field);
                        if !valid {
                            key[0] = "invalid".into()
                        }
                        *stats.entry(key).or_default() += 1;
                        continue;
                    }
                    if mode == "normalize"
                        && let Some(n) = norm.as_ref()
                    {
                        cols[index] = n.clone();
                    }
                    cols.push(valid.to_string());
                    cols.push(norm.unwrap_or_default());
                    if mode == "batch" {
                        cols.extend(FIELDS.map(field));
                    }
                }
            }
            emit(cols)?;
        }
        for (k, n) in stats {
            let mut c = k.to_vec();
            c.push(n.to_string());
            emit(c)?;
        }
        csv.flush()?;
    }
    if let Some(f) = tmp {
        f.persist_noclobber(opt.output.unwrap())?;
    }
    Ok(())
}
