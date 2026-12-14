"""Size stub for the sidecar: MarkItDown's .xlsx converter only calls
pandas.read_excel(stream, sheet_name=None, engine="openpyxl") and DataFrame.to_html(index=False).
Real pandas + numpy add ~60 MB, so this does the same with openpyxl alone."""
import html as _html

__version__ = "0-sidekix-stub"


def _cell(value):
    if value is None:
        return ""
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    return str(value)


class DataFrame:
    def __init__(self, rows):
        rows = [list(row) for row in rows]
        while rows and all(v is None for v in rows[-1]):
            rows.pop()
        width = max((len(r) for r in rows), default=0)
        # Drop all-empty trailing columns.
        while width > 0 and all((len(r) < width or r[width - 1] is None) for r in rows):
            width -= 1
        self._rows = [(r + [None] * width)[:width] for r in rows]

    def to_html(self, index=False, **kwargs):
        if not self._rows:
            return "<table></table>"
        head, body = self._rows[0], self._rows[1:]
        out = ["<table><thead><tr>"]
        out += [f"<th>{_html.escape(_cell(v))}</th>" for v in head]
        out.append("</tr></thead><tbody>")
        for row in body:
            out.append("<tr>" + "".join(f"<td>{_html.escape(_cell(v))}</td>" for v in row) + "</tr>")
        out.append("</tbody></table>")
        return "".join(out)


def read_excel(io, sheet_name=None, engine=None, **kwargs):
    import openpyxl

    book = openpyxl.load_workbook(io, read_only=True, data_only=True)
    try:
        sheets = {ws.title: DataFrame(ws.iter_rows(values_only=True)) for ws in book.worksheets}
    finally:
        book.close()
    if sheet_name is None:
        return sheets
    if isinstance(sheet_name, int):
        return list(sheets.values())[sheet_name]
    return sheets[sheet_name]
