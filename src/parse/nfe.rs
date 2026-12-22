//! NF-e, XML. Reads only the groups the checks need, all under `infNFe`.

use roxmltree::{Document, Node};
use rust_decimal::Decimal;

use super::{decimal, ncm, text};
use crate::cnpj;
use crate::error::{Error, Result};
use crate::model::{DocKind, DocView, Line, Party, Totals};

pub fn parse(xml: &str) -> Result<DocView> {
    let tree = Document::parse(xml)?;
    // `infNFe` sits under <NFe>, which an authorized file wraps in <nfeProc>.
    let inf = tree
        .descendants()
        .find(|n| n.tag_name().name() == "infNFe")
        .ok_or(Error::MissingElement("infNFe"))?;

    let emit = required(inf, "emit")?;
    let dest = required(inf, "dest")?;

    let mut lines = Vec::new();
    for det in children(inf, "det") {
        let prod = required(det, "prod")?;
        lines.push(Line {
            ncm: ncm(required_text(prod, "NCM")?)?,
            unit: Some(required_text(prod, "uCom")?.to_owned()),
            quantity: decimal("qCom", required_text(prod, "qCom")?)?,
            unit_price: None,
            line_total: None,
        });
    }
    if lines.is_empty() {
        return Err(Error::NoLines);
    }

    Ok(DocView {
        kind: DocKind::Nfe,
        exporter: Some(Party {
            name: required_text(emit, "xNome")?.to_owned(),
            tax_id: child_text(emit, "CNPJ").map(cnpj::normalize),
            country: None,
        }),
        importer: Some(Party {
            name: required_text(dest, "xNome")?.to_owned(),
            tax_id: None,
            country: child(dest, "enderDest").and_then(|e| child_text(e, "xPais")).and_then(text),
        }),
        lines,
        totals: volume_totals(inf)?,
        port_of_loading: child(inf, "exporta")
            .and_then(|e| child_text(e, "xLocExporta"))
            .and_then(text),
        incoterm: None,
        freight: None,
        insurance: None,
    })
}

/// Adds up the `transp/vol` groups. A total stays `None` if no group carries it.
fn volume_totals(inf: Node) -> Result<Totals> {
    let mut totals = Totals::default();
    let Some(transp) = child(inf, "transp") else {
        return Ok(totals);
    };
    for vol in children(transp, "vol") {
        add(&mut totals.net_kg, "pesoL", vol)?;
        add(&mut totals.gross_kg, "pesoB", vol)?;
        if let Some(value) = child_text(vol, "qVol") {
            totals.packages = value
                .parse()
                .ok()
                .and_then(|n: u32| totals.packages.unwrap_or(0).checked_add(n))
                .map(Some)
                .ok_or_else(|| Error::InvalidNumber { field: "qVol", value: value.to_owned() })?;
        }
    }
    Ok(totals)
}

fn add(total: &mut Option<Decimal>, field: &'static str, vol: Node) -> Result<()> {
    if let Some(value) = child_text(vol, field) {
        *total = Some(total.unwrap_or_default() + decimal(field, value)?);
    }
    Ok(())
}

// Tree helpers. There are two lifetimes here: 'a is the parsed tree, 'input is
// the XML text the tree borrows from. A node can't outlive either of them, which
// is why `parse` copies what it needs into owned `String`s before returning.

/// Direct children with this name. The namespace is ignored on purpose.
fn children<'a, 'input>(
    node: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(move |n| n.tag_name().name() == name)
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &'static str) -> Option<Node<'a, 'input>> {
    children(node, name).next()
}

/// The child's trimmed text; an empty element counts as absent.
fn child_text<'a>(node: Node<'a, '_>, name: &'static str) -> Option<&'a str> {
    child(node, name)?.text().map(str::trim).filter(|t| !t.is_empty())
}

fn required<'a, 'input>(node: Node<'a, 'input>, name: &'static str) -> Result<Node<'a, 'input>> {
    child(node, name).ok_or(Error::MissingElement(name))
}

fn required_text<'a>(node: Node<'a, '_>, name: &'static str) -> Result<&'a str> {
    child_text(node, name).ok_or(Error::MissingElement(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    const EMIT: &str =
        "<emit><CNPJ>99999999000191</CNPJ><xNome>CALCADOS EXEMPLO LTDA</xNome></emit>";
    const DEST: &str = "<dest><xNome>SAMPLE &amp; SONS LLC</xNome>\
                        <enderDest><xPais>ESTADOS UNIDOS</xPais></enderDest></dest>";
    const DET: &str = "<det nItem=\"1\"><prod><NCM>64039990</NCM><uCom>PR</uCom><qCom>12.0000</qCom></prod></det>";

    fn nfe(body: &str) -> Result<DocView> {
        parse(&format!(
            "<nfeProc xmlns=\"http://www.portalfiscal.inf.br/nfe\"><NFe><infNFe>{body}</infNFe></NFe></nfeProc>"
        ))
    }

    #[test]
    fn fills_the_doc_view_and_sums_the_volumes() {
        let doc = nfe(&format!(
            "{EMIT}{DEST}{DET}<transp>\
             <vol><qVol>1</qVol><pesoL>9.600</pesoL><pesoB>11.840</pesoB></vol>\
             <vol><qVol>2</qVol><pesoL>0.001</pesoL></vol></transp>\
             <exporta><xLocExporta>RIO GRANDE</xLocExporta></exporta>"
        ))
        .unwrap();
        assert_eq!(doc.exporter.unwrap().name, "CALCADOS EXEMPLO LTDA");
        let importer = doc.importer.unwrap();
        assert_eq!(importer.name, "SAMPLE & SONS LLC");
        assert_eq!(importer.country.as_deref(), Some("ESTADOS UNIDOS"));
        assert_eq!(doc.lines[0].quantity, dec!(12));
        assert_eq!(doc.totals.packages, Some(3));
        assert_eq!(doc.totals.net_kg, Some(dec!(9.601)));
        assert_eq!(doc.totals.gross_kg, Some(dec!(11.840)));
        assert_eq!(doc.port_of_loading.as_deref(), Some("RIO GRANDE"));
    }

    #[test]
    fn fields_the_document_does_not_carry_are_none() {
        let doc = nfe(&format!("{EMIT}{DEST}{DET}")).unwrap();
        assert_eq!(doc.totals, Totals::default());
        assert_eq!(doc.port_of_loading, None);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(matches!(parse("<NFe>"), Err(Error::Xml(_))));
        assert!(matches!(parse("<NFe/>"), Err(Error::MissingElement("infNFe"))));
        assert!(matches!(nfe(DEST), Err(Error::MissingElement("emit"))));
        assert!(matches!(nfe(&format!("{EMIT}{DEST}")), Err(Error::NoLines)));
    }
}
