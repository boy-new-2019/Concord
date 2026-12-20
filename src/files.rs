use crate::{model::*, process};
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{Reader, events::Event};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn extract_docx(data: Vec<u8>) -> Result<String> {
    let mut zip = ZipArchive::new(Cursor::new(data))?;
    let doc = zip.by_name("word/document.xml")?;
    ensure!(doc.size() <= 40_000_000, "文档正文过大");
    let mut buf = String::new();
    doc.take(40_000_001).read_to_string(&mut buf)?;
    ensure!(buf.len() <= 40_000_000, "文档正文过大");
    let mut reader = Reader::from_str(&buf);
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event()? {
            Event::DocType(_) => bail!("不支持包含 DTD 的文档"),
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                b"p" => out.push('\n'),
                b"tab" => out.push('\t'),
                b"br" => out.push('\n'),
                b"t" => in_text = true,
                _ => (),
            },
            Event::End(e) if e.local_name().as_ref() == b"t" => in_text = false,
            Event::Text(e) if in_text => out.push_str(&e.decode()?),
            Event::CData(e) if in_text => out.push_str(&e.decode()?),
            Event::GeneralRef(e) if in_text => {
                let escaped = format!("&{};", e.decode()?);
                out.push_str(&quick_xml::escape::unescape(&escaped)?);
            }
            Event::Eof => break,
            _ => (),
        }
    }
    Ok(out)
}
pub fn import(p: &Path) -> Result<Source> {
    ensure!(
        p.metadata()?.len() <= 40 * 1024 * 1024,
        "文件超过 40 MB，请先拆分"
    );
    let s = match p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .as_str()
    {
        "pdf" => {
            let bin =
                process::find("pdftotext.exe").context("未找到 pdftotext，请粘贴 PDF 正文")?;
            let r = process::run(
                &bin,
                &["-enc", "UTF-8", "-nopgbrk", &p.to_string_lossy(), "-"],
                &home(),
                "",
                60,
                None,
            )?;
            ensure!(r.code == 0, "PDF 读取失败，请检查是否加密");
            r.out
        }
        "docx" => extract_docx(fs::read(p)?)?,
        _ => {
            let b = fs::read(p)?;
            if let Some((encoding, len)) = encoding_rs::Encoding::for_bom(&b) {
                encoding
                    .decode_without_bom_handling(&b[len..])
                    .0
                    .into_owned()
            } else if let Ok(x) = std::str::from_utf8(&b) {
                x.to_owned()
            } else {
                encoding_rs::GB18030.decode(&b).0.into_owned()
            }
        }
    };
    let s = s.trim();
    ensure!(
        !s.is_empty() && !s.contains('\0'),
        "未提取到正文，扫描件需先做 OCR"
    );
    ensure!(length(s) <= 160000, "单个附件超过 16 万字符");
    Ok(Source {
        name: p.file_name().unwrap().to_string_lossy().into_owned(),
        content: s.into(),
        ..Default::default()
    })
}
pub fn export(p: &Path, text: &str) -> Result<()> {
    if !p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("docx"))
    {
        return write(p, format!("\u{feff}{text}"));
    }
    let mut doc = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        let n = line.chars().take_while(|&c| c == '#').count();
        let head = (1..=6).contains(&n) && line[n..].starts_with(char::is_whitespace);
        let t: String = if head { line[n..].trim() } else { line }
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect();
        let font = if head { "微软雅黑" } else { "宋体" };
        let size = if head {
            if n == 1 { 36 } else { 29 }
        } else {
            24
        };
        let level = if head {
            format!("<w:keepNext/><w:outlineLvl w:val=\"{}\"/>", n - 1)
        } else {
            String::new()
        };
        doc += &format!(
            r#"<w:p><w:pPr>{level}<w:spacing w:before="{}" w:after="120" w:line="380"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:eastAsia="{font}"/>{}<w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            if head { 220 } else { 0 },
            if head { "<w:b/>" } else { "" },
            quick_xml::escape::escape(&t)
        )
    }
    doc += r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440"/></w:sectPr></w:body></w:document>"#;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        ("word/document.xml", doc.as_str()),
    ] {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(data.as_bytes())?
    }
    write(p, zip.finish()?.into_inner())
}
