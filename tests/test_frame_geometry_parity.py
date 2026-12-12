"""用原测试的 fake API 导出并复核边框几何样例。"""

import json
import sys
from dataclasses import asdict
from pathlib import Path

import pytest
import test_winapi as old

from wm import winapi
from wm.types import Rect

FIXTURE = (
    Path(__file__).resolve().parents[1]
    / "app/src-tauri/crates/wm-core/tests/fixtures/frame_geometry.json"
)
CASES = (
    old.test_set_window_rect_shadow_margin_compensation,
    old.test_set_window_rect_asymmetric_high_dpi_margins,
    old.test_set_window_rect_falls_back_when_dwm_fails,
)


def rect_from_edges(edges: tuple[int, int, int, int]) -> dict[str, int]:
    left, top, right, bottom = edges
    return asdict(Rect(left, top, right - left, bottom - top))


def export() -> None:
    cases = []
    for test in CASES:
        libs = old._FakeWin32Libs()
        original = winapi._apply_window_rect
        with pytest.MonkeyPatch.context() as patch:
            patch.setattr(winapi, "_LIBS", libs)

            def capture(hwnd: int, target: Rect, libs=libs, original=original, test=test) -> None:
                window = libs.windows[hwnd]
                outer = rect_from_edges(window.outer_rect)
                visible = rect_from_edges(window.visible_rect) if window.visible_rect else None
                margins = winapi._get_invisible_margins(hwnd)
                original(hwnd, target)
                call = [args for name, args in libs.calls if name == "SetWindowPos"][-1]
                cases.append(
                    dict(
                        name=test.__name__,
                        outer=outer,
                        visible=visible,
                        target=asdict(target),
                        margins=list(margins),
                        result=list(call[1:5]),
                    )
                )

            patch.setattr(winapi, "_apply_window_rect", capture)
            test(libs)
    FIXTURE.parent.mkdir(parents=True, exist_ok=True)
    FIXTURE.write_text(json.dumps(cases, indent=2) + "\n", encoding="utf-8")


def test_original_fake_api_against_shared_fixture(monkeypatch: pytest.MonkeyPatch) -> None:
    cases = json.loads(FIXTURE.read_text(encoding="utf-8"))
    # 排序后比较完整列表，避免漏组或重复时循环仍然通过。
    assert sorted(case["name"] for case in cases) == sorted(test.__name__ for test in CASES)
    for case in cases:
        libs = old._FakeWin32Libs()
        monkeypatch.setattr(winapi, "_LIBS", libs)

        def edges(rect: dict[str, int]) -> tuple[int, int, int, int]:
            return (rect["x"], rect["y"], rect["x"] + rect["width"], rect["y"] + rect["height"])

        visible = case["visible"]
        libs.windows[1] = old._FakeWindow(
            hwnd=1,
            outer_rect=edges(case["outer"]),
            visible_rect=edges(visible) if visible else None,
        )
        assert list(winapi._get_invisible_margins(1)) == case["margins"]
        winapi._apply_window_rect(1, Rect(**case["target"]))
        call = [args for name, args in libs.calls if name == "SetWindowPos"][-1]
        assert list(call[1:5]) == case["result"]


if __name__ == "__main__" and sys.argv[1:] == ["--export"]:
    export()
