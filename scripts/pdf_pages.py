# SPDX-License-Identifier: GPL-3.0-or-later
"""Prints the page number of each bookmark of a PDF as JSON (used for tables of contents)."""
import json, sys
from pypdf import PdfReader

reader = PdfReader(sys.argv[1])
pages = []


def walk(items):
    for item in items:
        if isinstance(item, list):
            walk(item)
        else:
            pages.append([item.title, reader.get_destination_page_number(item) + 1])


walk(reader.outline)
print(json.dumps(pages))
