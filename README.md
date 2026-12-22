# comex-check

[![CI](https://github.com/absolute-ctrl/comex-checker/actions/workflows/ci.yml/badge.svg)](https://github.com/absolute-ctrl/comex-checker/actions/workflows/ci.yml)

A command-line tool for Brazilian exporters and customs brokers. It reads one shipment's NF-e,
Commercial Invoice and Packing List, and flags every field where they disagree.

![comex-check finding a wrong NCM split](docs/demo.png)

Here all three documents add up to 180 pairs, but the invoice splits them differently between the two
NCMs.

## Why it exists

Export documents are often cross-checked by hand, field by field. The mistakes that slip through are
the ones that look right at a glance: totals that match while the split per NCM does not, a weight
rounded on one document only, a freight line on an FOB invoice. This tool checks them all in one
command, with no tolerance.

## What it checks

| Compared between documents | Checked on the invoice alone |
| --- | --- |
| Exporter name and CNPJ | Quantity × unit price = line total |
| Importer name and country | Lines add up to the invoice total |
| NCM list, quantity and unit per NCM | Freight and insurance fit the incoterm |
| Net weight, gross weight, packages | |
| Port of loading | |

Each finding is Critical or Advisory. The exact rules are in [docs/checks.md](docs/checks.md).

## Install

You need [Rust](https://rustup.rs) 1.89 or later and a C compiler, which builds the bundled SQLite.

```bash
cargo install --git https://github.com/absolute-ctrl/comex-checker
```

## Usage

From a clone of this repository, on the sample files:

```bash
comex-check check --nfe tests/fixtures/ncm_split/nfe.xml --invoice tests/fixtures/ncm_split/invoice.json --packing tests/fixtures/ncm_split/packing.csv
```

| Exit code | Meaning |
| --- | --- |
| `0` | no mismatches |
| `1` | at least one finding, Critical or Advisory |
| `2` | a file could not be read, or another error |

If a document lacks a field, that comparison is skipped and listed under "Not compared". It does not
change the exit code.

Options for `check`:

- `--format json` prints the result as JSON.
- `--save` stores the result in a local SQLite file, `comex-check.db` in the current folder. Use
  `--db FILE` for another place.

`comex-check history` lists the saved checks, and `comex-check history 2` shows the findings of
check 2.

## Input formats

**NF-e:** the XML layout 4.00. Only `emit`, `dest`, `det/prod`, `transp/vol` and `exporta` are read.

**Commercial Invoice:** JSON. Numbers are strings, except the package count, so they never pass
through floating point. Unknown fields are rejected, so a typo can't hide a value.

```json
{
  "number": "EX-0001/2027",
  "date": "2027-01-15",
  "exporter": { "name": "CALCADOS EXEMPLO LTDA", "tax_id": "99.999.999/0001-91" },
  "buyer": { "name": "SAMPLE FOOTWEAR IMPORTS LLC", "country": "United States" },
  "incoterm": "FOB",
  "currency": "USD",
  "port_of_loading": "RIO GRANDE",
  "freight": null,
  "insurance": null,
  "lines": [
    { "ncm": "64039990", "description": "Women's leather boots", "unit": "PR", "quantity": "120", "unit_price": "18.50", "line_total": "2220.00" }
  ],
  "totals": { "amount": "2220.00", "net_kg": "96.500", "gross_kg": "118.400", "packages": 10 }
}
```

**Packing List:** CSV, comma-separated, a dot as decimal separator, one row per carton. The columns
`exporter_name` and `exporter_tax_id` are optional.

```csv
carton,ncm,pairs,net_kg,gross_kg
1,64039990,12,9.650,11.840
2,64039990,12,9.650,11.840
```

Complete examples are in [tests/fixtures](tests/fixtures).

## Design

```
NF-e XML ─────┐
Invoice JSON ─┼─ parse ─> DocView ×3 ─> checks ─> findings ─> table, JSON, SQLite
Packing CSV ──┘
```

- **One model.** Each parser returns the same struct, `DocView`, so the checks know nothing about file
  formats. A new document type means a new parser.
- **A library with a thin CLI.** `main.rs` only reads arguments, calls the library and sets the exit
  code. Each check is tested on structs built in memory, with no files.
- **`Decimal`, not `f64`.** In binary floating point, 0.1 + 0.2 is not 0.3. A check with no tolerance
  would report differences that aren't in the documents.
- **Skipped is not passed.** A field missing from a document is reported, not silently ignored.

## Testing

```bash
cargo test
```

Unit tests sit next to each parser and check. `tests/fixtures.rs` runs whole shipments with a planted
mistake, and `tests/cli.rs` runs the real binary. CI also runs `cargo fmt --check` and `cargo clippy`.

## Roadmap

- DANFE and invoice PDFs as input
- Certificate of Origin, DU-E and Letter of Credit
- Value check between BRL and USD
- Several invoices against one NF-e

## Disclaimer

All sample data is fictional. This is a personal project, not tax or customs advice.

## License

[MIT](LICENSE)
