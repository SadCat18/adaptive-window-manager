use serde_json::Value;
use wm_core::frame_geometry::{
    invisible_margins, outer_for_visible, FrameMargins, GeometryError, Rect,
};
fn rect(v: &Value) -> Rect {
    let n = |k: &str| i32::try_from(v[k].as_i64().unwrap()).unwrap();
    Rect {
        x: n("x"),
        y: n("y"),
        width: n("width"),
        height: n("height"),
    }
}
#[test]
fn shared_python_fixtures() {
    let cases: Value = serde_json::from_str(include_str!("fixtures/frame_geometry.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let list = |name: &str| -> Vec<i32> {
            case[name]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| i32::try_from(v.as_i64().unwrap()).unwrap())
                .collect()
        };
        let m = list("margins");
        let margins = FrameMargins {
            left: m[0],
            top: m[1],
            right: m[2],
            bottom: m[3],
        };
        let visible = (!case["visible"].is_null()).then(|| rect(&case["visible"]));
        assert_eq!(
            invisible_margins(rect(&case["outer"]), visible),
            Ok(margins),
            "{}",
            case["name"]
        );
        let r = list("result");
        assert_eq!(
            outer_for_visible(rect(&case["target"]), margins),
            Ok(Rect {
                x: r[0],
                y: r[1],
                width: r[2],
                height: r[3]
            }),
            "{}",
            case["name"]
        );
    }
}
#[test]
fn signed_and_boundaries() {
    let outer = Rect {
        x: -100,
        y: -100,
        width: 50,
        height: 50,
    };
    let visible = Rect {
        x: -105,
        y: -103,
        width: 60,
        height: 56,
    };
    let margins = FrameMargins {
        left: -5,
        top: -3,
        right: -5,
        bottom: -3,
    };
    assert_eq!(invisible_margins(outer, Some(visible)), Ok(margins));
    assert_eq!(outer_for_visible(visible, margins), Ok(outer));
    assert_eq!(
        outer_for_visible(
            Rect {
                width: 0,
                ..visible
            },
            margins
        ),
        Err(GeometryError::InvalidSize)
    );
    assert_eq!(
        outer_for_visible(
            Rect {
                x: i32::MIN,
                ..visible
            },
            FrameMargins { left: 1, ..margins }
        ),
        Err(GeometryError::Overflow)
    );
    assert_eq!(
        invisible_margins(
            Rect {
                x: i32::MAX,
                ..outer
            },
            None
        ),
        Err(GeometryError::Overflow)
    );
    assert_eq!(
        invisible_margins(
            Rect {
                x: i32::MIN,
                width: 1,
                ..outer
            },
            Some(Rect {
                x: i32::MAX - 1,
                width: 1,
                ..outer
            })
        ),
        Err(GeometryError::Overflow)
    );
    assert_eq!(
        outer_for_visible(
            Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10
            },
            FrameMargins {
                left: -10,
                top: 0,
                right: 0,
                bottom: 0
            }
        ),
        Err(GeometryError::InvalidSize)
    );
    assert_eq!(
        outer_for_visible(
            Rect {
                x: -1,
                y: 0,
                width: 1,
                height: 1
            },
            FrameMargins {
                left: i32::MAX,
                top: 0,
                right: -i32::MAX,
                bottom: 0
            }
        ),
        Ok(Rect {
            x: i32::MIN,
            y: 0,
            width: 1,
            height: 1
        })
    );
}
