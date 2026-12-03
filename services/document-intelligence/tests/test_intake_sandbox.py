import io

import pymupdf
import pytest
from conftest import read

from udip_lab import cli, overlay
from udip_lab.errors import InputRejected
from udip_lab.extract import extract, render
from udip_lab.intake import Limits, sniff
from udip_lab.sandbox import SandboxFailure, extract_sandboxed


def rejected(data, **kwargs):
    with pytest.raises(InputRejected) as caught:
        extract(data, **kwargs)
    return caught.value.code


def test_type_is_decided_by_content_not_name():
    assert sniff(b"%PDF-1.7 rest") == "pdf"
    assert sniff(b"\x89PNG\r\n\x1a\n...") == "png"
    assert sniff(b"\xff\xd8\xff\xe0...") == "jpeg"
    assert rejected(b"just some text, called invoice.pdf") == "unsupported_type"
    assert rejected(b"MZ\x90\x00 executable") == "unsupported_type"


def test_empty_and_oversized_files_are_refused():
    assert rejected(b"") == "corrupt"
    assert rejected(read("invoice-en-ruled"), limits=Limits(max_bytes=1000)) == "too_large"


def test_garbage_after_a_pdf_header_is_refused_cleanly():
    assert rejected(b"%PDF-1.7\n" + bytes(range(256)) * 40) == "corrupt"


def test_encrypted_pdfs_are_refused():
    doc = pymupdf.open()
    doc.new_page().insert_text((50, 50), "secret")
    protected = doc.tobytes(encryption=pymupdf.PDF_ENCRYPT_AES_256, user_pw="u", owner_pw="o")
    assert rejected(protected) == "encrypted"


def test_page_count_and_page_size_limits():
    assert rejected(read("invoice-multipage"), limits=Limits(max_pages=2)) == "too_many_pages"
    doc = pymupdf.open()
    doc.new_page(width=14_400, height=14_400)
    huge = doc.tobytes()
    assert rejected(huge, limits=Limits(max_page_points=10_000)) == "page_too_large"


def test_render_refuses_a_page_over_the_pixel_budget():
    with pytest.raises(InputRejected) as caught:
        render(read("invoice-en-ruled"), 300, limits=Limits(max_render_pixels=1_000_000))
    assert caught.value.code == "page_too_large"


def test_render_returns_png_at_the_requested_scale():
    (png,) = render(read("invoice-en-ruled"), 144)
    assert png.startswith(b"\x89PNG")
    from PIL import Image

    assert Image.open(io.BytesIO(png)).size == (1190, 1684)


def test_sandboxed_extraction_matches_in_process_extraction():
    data = read("invoice-en-ruled")
    assert extract_sandboxed(data, filename="a.pdf") == extract(data, filename="a.pdf")


def test_sandbox_passes_refusals_through():
    with pytest.raises(InputRejected) as caught:
        extract_sandboxed(b"not a document")
    assert caught.value.code == "unsupported_type"


def test_sandbox_enforces_its_limits():
    data = read("invoice-en-ruled")
    with pytest.raises(SandboxFailure):
        extract_sandboxed(data, timeout=0.001)
    with pytest.raises(SandboxFailure):
        extract_sandboxed(data, memory_bytes=64 * 1024 * 1024)


def test_sandbox_child_gets_an_empty_environment_and_a_scratch_directory(monkeypatch):
    import os
    import subprocess

    monkeypatch.setenv("UDIP_SECRET_FOR_TEST", "leak")
    seen = {}
    real = subprocess.run

    def spy(command, **kwargs):
        seen.update(kwargs, input_path=command[-2])
        return real(command, **kwargs)

    monkeypatch.setattr(subprocess, "run", spy)
    assert extract_sandboxed(read("receipt-narrow"))["pages"]
    assert seen["env"] == {}
    assert seen["cwd"] != os.getcwd() and seen["cwd"] in seen["input_path"]
    assert not os.path.exists(seen["input_path"]), "the scratch copy of the upload is removed"


def test_overlay_keeps_the_page_image_size(models):
    data = read("invoice-en-ruled")
    (png,) = render(data, 100)
    from PIL import Image

    drawn = overlay.draw(png, models["invoice-en-ruled"]["pages"][0], [], 100)
    assert Image.open(io.BytesIO(drawn)).size == Image.open(io.BytesIO(png)).size
    assert drawn != png


def test_cli_extract_writes_the_model_and_images(tmp_path, capsys):
    from conftest import SOURCES

    code = cli.main(["extract", str(SOURCES / "invoice-multipage.pdf"), "--out", str(tmp_path), "--dpi", "72"])
    assert code == 0
    names = sorted(p.name for p in tmp_path.iterdir())
    assert names == ["page-1.overlay.png", "page-1.png", "page-2.overlay.png", "page-2.png", "page-3.overlay.png", "page-3.png", "page-model.json"]
    assert "3 pages" not in capsys.readouterr().out  # one summary line per page, not a total


def test_cli_extract_rejects_non_documents(tmp_path, capsys):
    fake = tmp_path / "invoice.pdf"
    fake.write_text("hello")
    assert cli.main(["extract", str(fake), "--out", str(tmp_path / "out")]) == 2
    assert "unsupported_type" in capsys.readouterr().err
