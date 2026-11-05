use crate::Detection;

pub fn bbox_center(bbox: [f32; 4]) -> (f32, f32) {
    (bbox[0] + bbox[2] * 0.5, bbox[1] + bbox[3] * 0.5)
}

pub fn bbox_aspect_ratio(bbox: [f32; 4]) -> f32 {
    let w = bbox[2].max(1e-6);
    let h = bbox[3].max(1e-6);
    w / h
}

pub fn point_in_polygon(x: f32, y: f32, polygon: &[[f32; 2]]) -> bool {
    if polygon.len() < 3 {
        return true;
    }
    let mut inside = false;
    let n = polygon.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (polygon[i][0], polygon[i][1]);
        let (xj, yj) = (polygon[j][0], polygon[j][1]);
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / (yj - yi).max(1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn detection_in_zone(det: &Detection, polygon: &[[f32; 2]]) -> bool {
    let (cx, cy) = bbox_center(det.bbox);
    point_in_polygon(cx, cy, polygon)
}

pub fn norm_distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

pub fn iou(a: [f32; 4], b: [f32; 4]) -> f32 {
    let ax2 = a[0] + a[2];
    let ay2 = a[1] + a[3];
    let bx2 = b[0] + b[2];
    let by2 = b[1] + b[3];
    let ix1 = a[0].max(b[0]);
    let iy1 = a[1].max(b[1]);
    let ix2 = ax2.min(bx2);
    let iy2 = ay2.min(by2);
    let iw = (ix2 - ix1).max(0.0);
    let ih = (iy2 - iy1).max(0.0);
    let inter = iw * ih;
    let area_a = a[2] * a[3];
    let area_b = b[2] * b[3];
    let union = area_a + area_b - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}
