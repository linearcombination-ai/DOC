"""
One document request for the whole Bible: all 66 books, for two languages (Cebuano, ceb, and English, en), with every resource type both languages
offer. It is slow (minutes on a fast service, far longer on a slow one) and asks for several hundred resources in one request, so it carries the
`all` marker, which DOC's CI marker expression excludes: it runs on its own, e.g. `pytest -m all tests/e2e/doc/test_all_books_all_resources.py`.

It asserts that the request is accepted, that a finished document exists, and that every book is in it: the HTML holds exactly as many scripture chapters
as the requested books have (1189 for the whole Bible, for each language).
"""

import os
import re

import pytest
from doc.config import settings
from doc.domain import model
from doc.entrypoints.app import app
from fastapi.testclient import TestClient
from tests.shared.utils import check_result

LANGUAGES = ("ceb", "en")


@pytest.mark.all
def test_all_66_books_ceb_en_all_resource_types() -> None:
    with TestClient(app=app, base_url=settings.api_test_url()) as client:
        chapters_in_books = client.get("/chapters_in_books").json()
        assert len(chapters_in_books) == 66, "the canon has 66 books"
        resource_requests: list[dict[str, str]] = []
        expected_chapters = 0
        for lang_code in LANGUAGES:
            offered = {code for code, _name in client.get(f"/book_codes_for_lang/{lang_code}").json()}
            missing = sorted(set(chapters_in_books) - offered)
            assert not missing, f"{lang_code} does not offer all 66 books, it lacks {missing}"
            book_codes = ",".join(chapters_in_books)
            resource_types = client.get(f"/resource_types/{lang_code}/{book_codes}").json()
            assert resource_types, f"{lang_code} offers no resource types"
            for resource_type, _name in resource_types:
                for book_code in chapters_in_books:
                    resource_requests.append({"lang_code": lang_code, "resource_type": resource_type, "book_code": book_code})
            expected_chapters += sum(len(chapters) for chapters in chapters_in_books.values())
        response = client.post(
            "/documents",
            json={
                "email_address": settings.TO_EMAIL_ADDRESS,
                "assembly_strategy_kind": model.AssemblyStrategyEnum.INTERLEAVE_BY_BOOK,
                "assembly_layout_kind": model.AssemblyLayoutEnum.ONE_COLUMN,
                "layout_for_print": False,
                "generate_pdf": False,
                "generate_epub": False,
                "generate_docx": False,
                "resource_requests": resource_requests,
            },
        )
        assert response.status_code == 200, response.text
        key = check_result(response, "html", poll_duration=15)
    with open(os.path.join(settings.DOCUMENT_OUTPUT_DIR, f"{key}.html"), "r") as fin:
        html = fin.read()
    assert 'class="versemarker"' in html, "No verses found in HTML"
    chapters = len(re.findall(r'class="chaptermarker"', html))
    assert chapters == expected_chapters, f"{chapters} chapters in the document, the request covers {expected_chapters}"
