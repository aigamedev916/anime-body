// Screen layout: item groups, 12 sample people, expressions, markers on the body. Text is [English, Japanese] pairs. Ranges and standard values are read from the library, not written here

export const GIRTHS = ["neck_cm", "bust_cm", "waist_cm", "hip_cm", "thigh_cm", "calf_cm"];
export const GROUPS = {
  body: [[["Whole body", "全体"], ["height_cm", "body_fat_pct"]], [["Girths", "まわりの長さ"], GIRTHS], [["Widths and lengths", "幅と長さ"], ["shoulder_width", "arm_length", "leg_length"]]],
  face: [
    [["Outline", "輪郭"], ["face_width_mm", "jaw_width_mm", "chin_length_mm", "chin_forward_mm", "face_fat_pct"]],
    [["Eyes", "目"], ["eye_spacing_mm", "eye_height_mm", "eye_tilt_deg"]],
    [["Nose", "鼻"], ["nose_forward_mm", "nose_length_mm"]],
    [["Mouth", "口"], ["mouth_width_mm", "mouth_height_mm"]],
  ],
};

export const LABELS = {
  height_cm: ["Height", "身長"], body_fat_pct: ["Body fullness", "体の肉付き"], neck_cm: ["Neck", "首まわり"], bust_cm: ["Bust", "胸まわり"], waist_cm: ["Waist", "腰のくびれまわり"], hip_cm: ["Hips", "お尻まわり"], thigh_cm: ["Thigh", "太ももまわり"], calf_cm: ["Calf", "ふくらはぎまわり"],
  shoulder_width: ["Shoulder width", "肩幅"], arm_length: ["Arm length (vs. height)", "腕の長さ（身長に占める割合）"], leg_length: ["Leg length (vs. height)", "脚の長さ（身長に占める割合）"],
  face_width_mm: ["Face width", "顔の幅"], jaw_width_mm: ["Jaw width", "えらの幅"], chin_length_mm: ["Chin length", "あごの長さ"], chin_forward_mm: ["Chin projection", "あご先の出"], face_fat_pct: ["Face fullness", "顔の肉付き"],
  eye_spacing_mm: ["Eye spacing", "目の間隔"], eye_height_mm: ["Eye height", "目の高さ"], eye_tilt_deg: ["Eye tilt", "目の傾き"], nose_forward_mm: ["Nose projection", "鼻の高さ"], nose_length_mm: ["Nose length", "鼻の長さ"],
  mouth_width_mm: ["Mouth width", "口の幅"], mouth_height_mm: ["Mouth position", "口の位置"],
};

/** By name ending: unit, decimals, step, and whether written as a difference from standard */
const KINDS = { cm: ["cm", 1, 0.1, false], mm: ["mm", 1, 0.1, true], deg: [["°", "度"], 1, 0.1, true], pct: ["%", 0, 1, false], width: [["×", "倍"], 2, 0.01, false], length: [["×", "倍"], 2, 0.01, false] };
export const kind = (name) => { const [unit, digits, step, signed] = KINDS[name.split("_").pop()]; return { unit, digits, step, signed }; };

const ROUND = { face_width_mm: 6, chin_length_mm: -4, eye_spacing_mm: 2 };
const LONG = { face_width_mm: -5, chin_length_mm: 5, nose_forward_mm: 2, eye_tilt_deg: 4 };
/** The 12 sample people. values makes, from the library's item list, the values of items that differ from standard */
export const PEOPLE = [
  [["Standard", "標準体型"], ["No changes", "何も変えない"], ["the standard body comes out as it is", "標準体型がそのまま出るか"], () => ({})],
  [["Petite", "小柄"], ["Height −12 cm", "身長 −12cm"], ["where the limbs and neck join", "手足と首のつながり"], (I) => ({ height_cm: I.height_cm.std - 12 })],
  [["Long legs", "長い脚"], ["Height +14 cm, legs 1.04", "身長 +14cm、脚 1.04"], ["hips and knees", "脚の付け根とひざ"], (I) => ({ height_cm: I.height_cm.std + 14, leg_length: 1.04 })],
  [["Slim", "細い"], ["All girths −8%", "まわり全部 −8%"], ["collarbones, ribs and underarms", "鎖骨・あばら・わき"], (I) => girths(I, 0.92)],
  [["Fuller", "太め"], ["All girths +15%", "まわり全部 +15%"], ["underarms, inner thighs, backs of the knees", "わき・内もも・ひざ裏"], (I) => girths(I, 1.15)],
  [["Large bust", "胸が大きい"], ["Bust +10%", "胸まわり +10%"], ["folds along the edge of the bust", "胸の縁の折れ"], (I) => ({ bust_cm: 1.1 * I.bust_cm.std })],
  [["Pear shape", "胸小・お尻大"], ["Bust −8%, hips +10%", "胸 −8%、お尻 +10%"], ["how opposite changes join", "上下で逆に変えたつながり"], (I) => ({ bust_cm: 0.92 * I.bust_cm.std, hip_cm: 1.1 * I.hip_cm.std })],
  [["Neck, shoulders", "肩と首"], ["Width 1.08, neck +8%", "肩幅 1.08、首 +8%"], ["where the neck meets the head", "首と頭の継ぎ目"], (I) => ({ shoulder_width: 1.08, neck_cm: 1.08 * I.neck_cm.std })],
  [["Round face", "丸い顔"], ["Face width +6 mm, etc.", "顔の幅 +6mm ほか"], ["blush around the eyes and cheeks", "目の周りと頬の赤み"], () => ROUND],
  [["Long face", "細長い顔"], ["Chin +5 mm, etc.", "あご +5mm ほか"], ["how the eyelids and mouth move", "まぶたと口の動き"], () => LONG],
  [["Tallest, thinnest", "細く長い端"], ["180 cm, thinnest", "身長 180cm、最も細い"], ["the end of the range", "範囲の端"], (I) => ({ ...girths(I, 0), height_cm: 180, leg_length: 1.05, ...LONG })],
  [["Shortest, fullest", "小さく太い端"], ["144 cm, fullest", "身長 144cm、最も太い"], ["the end of the range", "範囲の端"], (I) => ({ ...girths(I, 9), height_cm: 144, shoulder_width: 1.01, ...ROUND })],
].map(([name, what, check, values]) => ({ name, what, check, values }));
/** Sets the 6 girth items to factor times standard. Items out of range get the end value */
function girths(I, factor) {
  return Object.fromEntries(GIRTHS.map((n) => [n, Math.min(I[n].max, Math.max(I[n].min, factor * I[n].std))]));
}

export const FACES = [
  ["mouth", ["Mouth", "口"], { a: ["Ah", "あ"], i: ["Ee", "い"], u: ["Oo", "う"], e: ["Eh", "え"], o: ["Oh", "お"], smile: ["Smile", "笑顔"] }],
  ["eyes", ["Eyes", "目"], { blink: ["Blink", "まばたき"], joy: ["Joy", "笑い目"], wide: ["Wide", "見開き"], narrow: ["Narrow", "細め"] }],
  ["brows", ["Eyebrows", "眉"], { raise: ["Raise", "上げる"], worry: ["Worry", "困る"], frown: ["Frown", "寄せる"], soft: ["Soft", "穏やか"] }],
];
export const POSE_NAMES = { stand: ["Stand", "立つ"], arms_out: ["Arms out", "腕を横に伸ばす"], arms_up: ["Arms up", "腕を上げる"], walk: ["Walk", "歩く"], sit: ["Sit", "座る"], squat: ["Squat", "しゃがむ"] };

/** Where to draw the line of the touched item. A height on the standard body (m; "Where it is measured" in body_gen/README.md), a bone name, or a part name */
export const PLACES = {
  height_cm: { top: true }, neck_cm: { y: 1.317 }, bust_cm: { y: 1.165 }, waist_cm: { y: 1.035 }, hip_cm: { y: 0.83 }, thigh_cm: { y: 0.755 }, calf_cm: { y: 0.37 },
  shoulder_width: { bone: "leftUpperArm" }, arm_length: { bone: "leftHand" }, leg_length: { y: 0.795 },
  face_width_mm: { nose: true }, jaw_width_mm: { y: 1.3735 }, chin_length_mm: { chin: true }, chin_forward_mm: { chin: true }, face_fat_pct: { y: 1.3735 },
  nose_forward_mm: { nose: true }, nose_length_mm: { nose: true }, mouth_width_mm: { y: 1.3735 }, mouth_height_mm: { y: 1.3735 },
  eye_spacing_mm: { part: "iris" }, eye_height_mm: { part: "iris" }, eye_tilt_deg: { part: "iris" },
};
