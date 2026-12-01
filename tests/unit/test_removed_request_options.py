"""
Request options that were removed (the visual separator between
sections, "for print", and the compact layouts) must still be accepted
by the API, and ignored, since existing clients may still send them.
"""

import json

import pytest
from doc.domain import document_generator, model

RESOURCES = [{"lang_code": "en", "resource_type": "ulb", "book_code": "mat"}]


def new_style_body(**overrides: object) -> dict[str, object]:
    body: dict[str, object] = {
        "assembly_strategy_kind": "lbo",
        "assembly_layout_kind": "1c",
        "resource_requests": RESOURCES,
    }
    body.update(overrides)
    return body


def old_style_body(**overrides: object) -> dict[str, object]:
    return new_style_body(
        use_section_visual_separator=True,
        layout_for_print=True,
        assembly_layout_kind="1c_c",
        **overrides,
    )


def test_old_style_body_is_accepted_and_equals_the_new_style_body() -> None:
    old = model.DocumentRequest.model_validate(old_style_body())
    new = model.DocumentRequest.model_validate(new_style_body())
    assert old == new
    assert old.assembly_layout_kind == model.AssemblyLayoutEnum.ONE_COLUMN
    assert not hasattr(old, "layout_for_print")
    assert not hasattr(old, "use_section_visual_separator")
    assert "layout_for_print" not in old.model_dump()
    assert "use_section_visual_separator" not in old.model_dump()


def test_old_style_body_has_the_same_cache_key() -> None:
    old = model.DocumentRequest.model_validate(old_style_body())
    new = model.DocumentRequest.model_validate(new_style_body())
    assert document_generator.document_request_key(
        old
    ) == document_generator.document_request_key(new)


def test_old_style_json_body_is_accepted() -> None:
    old = model.DocumentRequest.model_validate_json(json.dumps(old_style_body()))
    new = model.DocumentRequest.model_validate_json(json.dumps(new_style_body()))
    assert old == new


@pytest.mark.parametrize("value", [True, False, None, "yes", 0])
def test_any_value_of_the_removed_flags_is_ignored(value: object) -> None:
    request = model.DocumentRequest.model_validate(
        new_style_body(layout_for_print=value, use_section_visual_separator=value)
    )
    assert request == model.DocumentRequest.model_validate(new_style_body())


def test_removed_compact_layouts_map_to_their_base_layouts() -> None:
    two_languages = [
        {"lang_code": "en", "resource_type": "ulb", "book_code": "mat"},
        {"lang_code": "fr", "resource_type": "ulb", "book_code": "mat"},
    ]
    for old_layout, layout in (
        ("1c_c", model.AssemblyLayoutEnum.ONE_COLUMN),
        (
            "2c_sl_sr_c",
            model.AssemblyLayoutEnum.TWO_COLUMN_SCRIPTURE_LEFT_SCRIPTURE_RIGHT,
        ),
    ):
        request = model.DocumentRequest.model_validate(
            new_style_body(
                assembly_strategy_kind="blo",
                assembly_layout_kind=old_layout,
                resource_requests=two_languages,
            )
        )
        assert request.assembly_layout_kind == layout


def test_compact_layouts_are_no_longer_enum_members() -> None:
    assert {layout.value for layout in model.AssemblyLayoutEnum} == {
        "1c",
        "2c_sl_sr",
        "stet",
    }


def test_unknown_layout_is_still_rejected() -> None:
    with pytest.raises(ValueError):
        model.DocumentRequest.model_validate(new_style_body(assembly_layout_kind="3c"))
