/*!
 * 러스트 펫 120 — Three.js 3D 로봇 마을 (v1.4.2 · 전체 화면·공장·은행·10단계 집·로봇 뷰·하늘)
 *
 * · 12마리 로봇을 실제 3D 지오메트리로 조립한다(마을 10 + 트랙 심판 + 상점 상인).
 * · 넓은 대지: 가운데 마을(집 10채·공원·분수·놀이터), **왼쪽 타원 트랙**, **오른쪽 상점**,
 *   북동쪽 **협동조합 공장**, 상가 아래 **마을 은행**, 남쪽 **신규 주거 단지**.
 * · 3D 월드가 화면 100% — 상단 칩·아이콘, 하단 슬림 바, 관찰자 모드, 컴팩트 장부 카드.
 * · [로봇 뷰] 1인칭으로 공장·은행 문 안에 들어가 생산 라인·창구·금고를 둘러본다.
 * · 러스트 엔진(world.rs·econ.rs)이 내려준 스냅샷을 60fps 로 보간해 움직인다.
 *   트랙 내기가 열리면 두 주자가 트랙을 한 바퀴 돌고, 심판이 결승선에서 판정하며
 *   결과가 말풍선으로 뜬다. 관전 로봇의 응원 투자는 중계 로그에 남는다.
 * · 돈을 번 로봇은 상점에 걸어가 장비(운동화·터보칩·부스터)와 집 업그레이드를 산다.
 *   집은 1단계 오두막 → 2층집 → 정원집 → 저택까지 외형이 실제로 바뀐다.
 * · 로봇 머리 위에 이름·보유 금액이 떠 있고, 자산 패널(setHud)로 전원의 살림을 본다.
 * · 외부 파일·인터넷 없이 동작한다(음원 파일 0B, Web Audio 합성).
 */
(function () {
  'use strict';

  var T = window.THREE;
  var stage = document.getElementById('stage');
  var canvas = document.getElementById('gl');
  var soundBtn = document.getElementById('sound');
  var errEl = document.getElementById('err');

  function fail(msg) {
    if (errEl) {
      errEl.hidden = false;
      errEl.textContent = msg;
    }
  }

  if (!T) {
    fail('three.js 를 불러오지 못했어요.');
    return;
  }

  var renderer;
  try {
    renderer = new T.WebGLRenderer({
      canvas: canvas,
      antialias: true,
      alpha: false,
      powerPreference: 'high-performance'
    });
  } catch (e) {
    fail('이 기기에서 WebGL 을 열지 못했어요.');
    return;
  }
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFSoftShadowMap;

  var scene = new T.Scene();
  var BG = new T.Color(0xbfe4ff);
  scene.background = BG;
  scene.fog = new T.Fog(0xbfe4ff, 150, 340);

  var camera = new T.PerspectiveCamera(42.5, 1, 0.1, 520);
  camera.position.set(0.2, 4.3, 12.0);

  // ---------------------------------------------------------------- 파란 하늘 · 구름 · 먼 산과 강
  // 기존 단색 베이지 배경을 없애고, 스카이돔 + 흘러가는 구름 + 지평선 산·강을 둔다.
  var skyDome = null;
  var cloudGroup = null;
  var skyTop = new T.Color(0x4f97e8);
  var skyMid = new T.Color(0x9fd0ff);
  var skyLow = new T.Color(0xe6f5ff);
  var skyCanvas = document.createElement('canvas');
  skyCanvas.width = 16;
  skyCanvas.height = 512;
  var skyTex = new T.CanvasTexture(skyCanvas);
  function paintSky(p) {
    var g = skyCanvas.getContext('2d');
    var gr = g.createLinearGradient(0, 0, 0, 512);
    gr.addColorStop(0, '#' + p.top.getHexString());
    gr.addColorStop(0.46, '#' + p.mid.getHexString());
    gr.addColorStop(0.78, '#' + p.low.getHexString());
    gr.addColorStop(1, '#' + p.low.getHexString());
    g.fillStyle = gr;
    g.fillRect(0, 0, 16, 512);
    skyTex.needsUpdate = true;
  }
  paintSky({ top: skyTop, mid: skyMid, low: skyLow });
  (function backdrop() {
    var dome = new T.Mesh(
      new T.SphereGeometry(230, 32, 24),
      new T.MeshBasicMaterial({ map: skyTex, side: T.BackSide, fog: false })
    );
    scene.add(dome);
    skyDome = dome;

    // 멀리 둘러선 산 — 지평선을 가리지 않게 낮고 푸르스름하게.
    var ridge = new T.Group();
    for (var i = 0; i < 26; i++) {
      var a = (i / 26) * Math.PI * 2 + 0.11;
      var r = 250 + (i % 3) * 18;
      var h = 17 + ((i * 7) % 14);
      var w = 52 + ((i * 5) % 26);
      var m = new T.Mesh(new T.ConeGeometry(w, h, 6),
        new T.MeshBasicMaterial({ color: new T.Color(0x9fbdd4).lerp(new T.Color(0xe2f2fb), (i % 4) / 4), fog: false }));
      m.position.set(Math.sin(a) * r, h / 2 - 3, Math.cos(a) * r);
      m.rotation.y = a;
      ridge.add(m);
    }
    scene.add(ridge);

    // 지평선 너머로 흐르는 강 — 먼 남서쪽에서 북동쪽으로 길게.
    // 강은 지평선 가까이 — 안개에 옅게 섞여 멀리 흐르는 물빛만 남긴다.
    var river = new T.Mesh(new T.PlaneGeometry(420, 34),
      new T.MeshBasicMaterial({ color: 0x7fc0e8, transparent: true, opacity: 0.55 }));
    river.rotation.x = -Math.PI / 2;
    river.rotation.z = 0.42;
    river.position.set(-40, -0.25, 158);
    scene.add(river);
    var river2 = new T.Mesh(new T.PlaneGeometry(360, 26),
      new T.MeshBasicMaterial({ color: 0x9ed4f2, transparent: true, opacity: 0.5 }));
    river2.rotation.x = -Math.PI / 2;
    river2.rotation.z = -0.55;
    river2.position.set(96, -0.25, -150);
    scene.add(river2);

    // 천천히 흘러가는 3D 구름
    var cloudTex = (function () {
      var c = document.createElement('canvas');
      c.width = 256;
      c.height = 128;
      var g = c.getContext('2d');
      g.clearRect(0, 0, 256, 128);
      var blobs = [[64, 74, 40], [104, 58, 46], [150, 68, 44], [190, 76, 32], [124, 84, 38], [86, 86, 30]];
      for (var k = 0; k < blobs.length; k++) {
        var b = blobs[k];
        var gr = g.createRadialGradient(b[0], b[1], 2, b[0], b[1], b[2]);
        gr.addColorStop(0, 'rgba(255,255,255,0.98)');
        gr.addColorStop(0.62, 'rgba(255,255,255,0.72)');
        gr.addColorStop(1, 'rgba(255,255,255,0)');
        g.fillStyle = gr;
        g.beginPath();
        g.arc(b[0], b[1], b[2], 0, 6.283);
        g.fill();
      }
      return new T.CanvasTexture(c);
    })();
    cloudGroup = new T.Group();
    for (var n = 0; n < 16; n++) {
      var ang = (n / 16) * Math.PI * 2 + n * 0.37;
      var dist = 140 + (n % 5) * 18;
      var cl = new T.Mesh(new T.PlaneGeometry(56 + (n % 4) * 14, 24 + (n % 3) * 6),
        new T.MeshBasicMaterial({ map: cloudTex, transparent: true, depthWrite: false, opacity: 0.92, fog: false }));
      cl.position.set(Math.sin(ang) * dist, 52 + (n % 4) * 14, Math.cos(ang) * dist);
      cl.userData.spin = 0.0016 + (n % 3) * 0.0008;
      cl.userData.base = ang;
      cloudGroup.add(cl);
    }
    scene.add(cloudGroup);

    // 대지 너머의 먼 들판 — 사방이 뚝 끊겨 보이지 않게.
    var far = new T.Mesh(new T.CircleGeometry(430, 72), mat(0x93c97c, { rough: 1 }));
    far.rotation.x = -Math.PI / 2;
    far.position.y = -0.3;
    scene.add(far);
    // 대지 동·서 바깥으로 흐르는 강 — 마을을 감싸는 물길
    [[-78, 0, 16, 0.06], [74, 0, 26, -0.05]].forEach(function (rv) {
      var river = new T.Mesh(new T.PlaneGeometry(rv[2], 260),
        new T.MeshBasicMaterial({ color: 0x8ccdf0, transparent: true, opacity: 0.92 }));
      river.rotation.x = -Math.PI / 2;
      river.rotation.z = rv[3];
      river.position.set(rv[0], -0.18, rv[1]);
      scene.add(river);
    });
  })();
  function updateSky(dt, t) {
    if (!cloudGroup) return;
    for (var i = 0; i < cloudGroup.children.length; i++) {
      var cl = cloudGroup.children[i];
      var a = cl.userData.base + t * 0.0045;
      var r = Math.hypot(cl.position.x, cl.position.z);
      cl.position.x = Math.sin(a) * r;
      cl.position.z = Math.cos(a) * r;
      cl.lookAt(camera.position.x, cl.position.y, camera.position.z);
      cl.position.y += Math.sin(t * 0.25 + i) * 0.002;
    }
  }

  // ---------------------------------------------------------------- 조명
  // 시안(DESIGN-NOTES)과 같은 조도 — sRGB 인코딩·톤매핑 없이 있는 그대로.
  var hemi = new T.HemisphereLight(0xfff1d8, 0x6d5a4c, 0.5);
  scene.add(hemi);
  var key = new T.DirectionalLight(0xfff4de, 1.0);
  key.position.set(15, 25, 13);
  key.castShadow = true;
  key.shadow.mapSize.set(2048, 2048);
  key.shadow.camera.left = -16;
  key.shadow.camera.right = 16;
  key.shadow.camera.top = 16;
  key.shadow.camera.bottom = -16;
  key.shadow.camera.near = 1;
  key.shadow.camera.far = 70;
  key.shadow.bias = -0.0008;
  key.shadow.radius = 2.5;
  scene.add(key);
  var fill = new T.DirectionalLight(0xbdd2ff, 0.26);
  fill.position.set(-14, 11, -9);
  scene.add(fill);
  var warm = new T.DirectionalLight(0xffc07a, 0.2);
  warm.position.set(-5, 7, -18);
  scene.add(warm);
  var glowLight = new T.PointLight(0xffd27a, 0.5, 14);
  glowLight.position.set(0, 2.4, 4.0);
  scene.add(glowLight);

  // ---------------------------------------------------------------- 작은 도구들
  function clamp(v, lo, hi) { return v < lo ? lo : (v > hi ? hi : v); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function approach(cur, target, rate, dt) {
    return cur + (target - cur) * clamp(1 - Math.exp(-rate * dt), 0, 1);
  }
  function wrapAngle(a) {
    while (a > Math.PI) a -= Math.PI * 2;
    while (a < -Math.PI) a += Math.PI * 2;
    return a;
  }
  function css(rgb) {
    if (!rgb) return '#ffc48c';
    if (rgb.isColor) {
      return 'rgb(' + Math.round(rgb.r * 255) + ',' + Math.round(rgb.g * 255) + ',' + Math.round(rgb.b * 255) + ')';
    }
    if (rgb.length < 3) return '#ffc48c';
    return 'rgb(' + Math.round(rgb[0]) + ',' + Math.round(rgb[1]) + ',' + Math.round(rgb[2]) + ')';
  }
  function shade(rgb, f) {
    var r = clamp((rgb && rgb[0] || 255) * f, 0, 255);
    var g = clamp((rgb && rgb[1] || 200) * f, 0, 255);
    var b = clamp((rgb && rgb[2] || 150) * f, 0, 255);
    return new T.Color(r / 255, g / 255, b / 255);
  }

  // ---------------------------------------------------------------- 기호 텍스처
  var glyphCache = {};
  function glyphTexture(kind, colorHex) {
    var key = kind + '|' + colorHex;
    if (glyphCache[key]) return glyphCache[key];
    var c = document.createElement('canvas');
    c.width = 128;
    c.height = 128;
    var g = c.getContext('2d');
    g.clearRect(0, 0, 128, 128);
    g.fillStyle = colorHex;
    g.strokeStyle = colorHex;
    g.shadowColor = colorHex;
    g.shadowBlur = 12;
    g.lineWidth = 9;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    if (kind === 'heart') {
      g.beginPath();
      g.moveTo(64, 104);
      g.bezierCurveTo(20, 74, 24, 34, 50, 30);
      g.bezierCurveTo(60, 28, 64, 38, 64, 42);
      g.bezierCurveTo(64, 38, 68, 28, 78, 30);
      g.bezierCurveTo(104, 34, 108, 74, 64, 104);
      g.closePath();
      g.fill();
    } else if (kind === 'note') {
      g.beginPath();
      g.ellipse(50, 92, 22, 16, -0.4, 0, Math.PI * 2);
      g.fill();
      g.beginPath();
      g.moveTo(70, 90);
      g.lineTo(70, 28);
      g.lineTo(96, 40);
      g.lineTo(96, 58);
      g.lineTo(78, 50);
      g.lineTo(78, 90);
      g.stroke();
    } else if (kind === 'bolt') {
      g.beginPath();
      g.moveTo(74, 14);
      g.lineTo(38, 70);
      g.lineTo(60, 70);
      g.lineTo(52, 114);
      g.lineTo(92, 56);
      g.lineTo(68, 56);
      g.closePath();
      g.fill();
    } else if (kind === 'star' || kind === 'sparkle') {
      g.beginPath();
      g.moveTo(64, 12);
      g.quadraticCurveTo(70, 58, 116, 64);
      g.quadraticCurveTo(70, 70, 64, 116);
      g.quadraticCurveTo(58, 70, 12, 64);
      g.quadraticCurveTo(58, 58, 64, 12);
      g.closePath();
      g.fill();
    } else if (kind === 'cloud') {
      g.beginPath();
      g.arc(46, 66, 22, 0, Math.PI * 2);
      g.arc(72, 58, 26, 0, Math.PI * 2);
      g.arc(94, 70, 18, 0, Math.PI * 2);
      g.fill();
    } else if (kind === 'drop') {
      g.beginPath();
      g.moveTo(64, 20);
      g.bezierCurveTo(92, 60, 96, 78, 96, 88);
      g.arc(64, 88, 32, 0, Math.PI, false);
      g.bezierCurveTo(32, 78, 36, 60, 64, 20);
      g.closePath();
      g.fill();
    } else if (kind === 'anger') {
      g.beginPath();
      g.moveTo(64, 22);
      g.lineTo(76, 54);
      g.lineTo(108, 54);
      g.lineTo(82, 74);
      g.lineTo(92, 108);
      g.lineTo(64, 86);
      g.lineTo(36, 108);
      g.lineTo(46, 74);
      g.lineTo(20, 54);
      g.lineTo(52, 54);
      g.closePath();
      g.fill();
    } else if (kind === 'zzz') {
      g.font = 'bold 74px Georgia, serif';
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.fillText('z', 44, 84);
      g.font = 'bold 50px Georgia, serif';
      g.fillText('z', 86, 50);
      g.font = 'bold 34px Georgia, serif';
      g.fillText('z', 108, 24);
    } else {
      // ?, !, ~ — 글꼴이 있는 문자만 쓴다.
      g.font = 'bold 92px Georgia, serif';
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.fillText(kind === 'question' ? '?' : (kind === 'alert' ? '!' : kind), 64, 66);
    }
    var tex = new T.CanvasTexture(c);
    glyphCache[key] = tex;
    return tex;
  }

  var GLYPH_BY_EFFECT = {
    heart: 'heart', note: 'note', question: 'question', bolt: 'bolt', zzz: 'zzz',
    sparkle: 'sparkle', star: 'star', drop: 'drop', anger: 'anger', cloud: 'cloud',
    exclaim: 'alert', dots: '~', food: 'note', steam: '~', none: 'note'
  };
  var SIGNAL_GLYPH = {
    '♪': 'note', '♥': 'heart', '?': 'question', '!': 'alert', '⚡': 'bolt',
    '✨': 'sparkle', '~': '~', 'z': 'zzz'
  };

  // ---------------------------------------------------------------- 로봇
  var geoCache = {};
  function roundedBoxGeo(w, h, d, r) {
    var key = [w, h, d, r].join('/');
    if (geoCache[key]) return geoCache[key];
    var shape = new T.Shape();
    var x = -w / 2;
    var y = -h / 2;
    shape.moveTo(x + r, y);
    shape.lineTo(x + w - r, y);
    shape.quadraticCurveTo(x + w, y, x + w, y + r);
    shape.lineTo(x + w, y + h - r);
    shape.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    shape.lineTo(x + r, y + h);
    shape.quadraticCurveTo(x, y + h, x, y + h - r);
    shape.lineTo(x, y + r);
    shape.quadraticCurveTo(x, y, x + r, y);
    var geo = new T.ExtrudeGeometry(shape, {
      depth: Math.max(0.01, d - 0.02),
      bevelEnabled: true,
      bevelSize: 0.012,
      bevelThickness: 0.012,
      bevelSegments: 2,
      curveSegments: 4
    });
    geo.translate(0, 0, -(d - 0.02) / 2);
    geo.computeVertexNormals();
    geoCache[key] = geo;
    return geo;
  }
  function boxGeo(w, h, d) {
    var key = 'b' + w + '/' + h + '/' + d;
    if (!geoCache[key]) geoCache[key] = new T.BoxGeometry(w, h, d);
    return geoCache[key];
  }
  function cylGeo(rt, rb, h, seg) {
    var key = 'c' + rt + '/' + rb + '/' + h + '/' + seg;
    if (!geoCache[key]) geoCache[key] = new T.CylinderGeometry(rt, rb, h, seg || 14);
    return geoCache[key];
  }
  function sphereGeo(r) {
    var key = 's' + r;
    if (!geoCache[key]) geoCache[key] = new T.SphereGeometry(r, 12, 10);
    return geoCache[key];
  }

  var shadowTex = (function () {
    var c = document.createElement('canvas');
    c.width = 128;
    c.height = 128;
    var g = c.getContext('2d');
    var grad = g.createRadialGradient(64, 64, 4, 64, 64, 62);
    grad.addColorStop(0, 'rgba(48,30,20,0.92)');
    grad.addColorStop(0.55, 'rgba(48,30,20,0.45)');
    grad.addColorStop(1, 'rgba(48,30,20,0)');
    g.fillStyle = grad;
    g.fillRect(0, 0, 128, 128);
    return new T.CanvasTexture(c);
  })();

  function LensCanvas() {
    this.canvas = document.createElement('canvas');
    this.canvas.width = 128;
    this.canvas.height = 128;
    this.ctx = this.canvas.getContext('2d');
    this.tex = new T.CanvasTexture(this.canvas);
  }
  LensCanvas.prototype.draw = function (eye, colorHex) {
    var g = this.ctx;
    g.clearRect(0, 0, 128, 128);
    g.fillStyle = colorHex;
    g.strokeStyle = colorHex;
    g.shadowColor = colorHex;
    g.shadowBlur = 18;
    g.lineWidth = 9;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    var cx = 64;
    var cy = 64;
    switch (eye) {
      case 'happy_arc':
      case 'crescent':
        g.beginPath();
        g.arc(cx, cy + 8, 34, Math.PI * 1.12, Math.PI * 1.88);
        g.stroke();
        break;
      case 'closed':
        g.beginPath();
        g.moveTo(cx - 32, cy);
        g.lineTo(cx + 32, cy);
        g.stroke();
        break;
      case 'wink':
        g.beginPath();
        g.arc(cx - 6, cy + 4, 30, Math.PI * 1.1, Math.PI * 1.9);
        g.stroke();
        g.beginPath();
        g.arc(cx + 18, cy + 6, 7, 0, Math.PI * 2);
        g.fill();
        break;
      case 'wide':
        g.beginPath();
        g.arc(cx, cy, 40, 0, Math.PI * 2);
        g.stroke();
        g.beginPath();
        g.arc(cx, cy, 16, 0, Math.PI * 2);
        g.fill();
        break;
      case 'half':
        g.beginPath();
        g.arc(cx, cy + 10, 30, Math.PI, Math.PI * 2);
        g.fill();
        break;
      case 'squint':
        g.beginPath();
        g.moveTo(cx - 32, cy - 10);
        g.lineTo(cx + 30, cy + 2);
        g.stroke();
        break;
      case 'cross':
        g.beginPath();
        g.moveTo(cx - 26, cy - 26);
        g.lineTo(cx + 26, cy + 26);
        g.moveTo(cx + 26, cy - 26);
        g.lineTo(cx - 26, cy + 26);
        g.stroke();
        break;
      case 'spiral':
        g.beginPath();
        for (var i = 0; i < 90; i++) {
          var a = i * 0.32;
          var r = 2 + i * 0.32;
          var px = cx + Math.cos(a) * r;
          var py = cy + Math.sin(a) * r;
          if (i === 0) g.moveTo(px, py); else g.lineTo(px, py);
        }
        g.stroke();
        break;
      case 'star':
        g.beginPath();
        for (var k = 0; k < 10; k++) {
          var ang = -Math.PI / 2 + k * Math.PI / 5;
          var rad = k % 2 === 0 ? 40 : 16;
          var sx = cx + Math.cos(ang) * rad;
          var sy = cy + Math.sin(ang) * rad;
          if (k === 0) g.moveTo(sx, sy); else g.lineTo(sx, sy);
        }
        g.closePath();
        g.fill();
        break;
      case 'heart':
        g.beginPath();
        g.moveTo(cx, cy + 30);
        g.bezierCurveTo(cx - 44, cy + 2, cx - 30, cy - 34, cx - 10, cy - 24);
        g.bezierCurveTo(cx - 2, cy - 20, cx, cy - 12, cx, cy - 8);
        g.bezierCurveTo(cx, cy - 12, cx + 2, cy - 20, cx + 10, cy - 24);
        g.bezierCurveTo(cx + 30, cy - 34, cx + 44, cy + 2, cx, cy + 30);
        g.closePath();
        g.fill();
        break;
      case 'tear':
        g.beginPath();
        g.arc(cx, cy - 4, 24, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.moveTo(cx + 26, cy + 16);
        g.bezierCurveTo(cx + 40, cy + 34, cx + 38, cy + 44, cx + 26, cy + 44);
        g.bezierCurveTo(cx + 14, cy + 44, cx + 12, cy + 34, cx + 26, cy + 16);
        g.fill();
        break;
      case 'dot':
        g.beginPath();
        g.arc(cx, cy, 14, 0, Math.PI * 2);
        g.fill();
        break;
      case 'sparkle':
        g.beginPath();
        g.arc(cx, cy, 18, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.moveTo(cx, cy - 44);
        g.lineTo(cx + 7, cy - 24);
        g.lineTo(cx, cy - 18);
        g.lineTo(cx - 7, cy - 24);
        g.closePath();
        g.fill();
        break;
      default:
        g.beginPath();
        g.arc(cx, cy, 26, 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.arc(cx + 9, cy - 9, 8, 0, Math.PI * 2);
        g.fillStyle = '#ffffff';
        g.shadowBlur = 0;
        g.fill();
        break;
    }
    this.tex.needsUpdate = true;
  };

  // ---------------------------------------------------------------- 마을 배치
  // 좌표는 모두 러스트(layout.rs)가 정한다 — 화면은 받아서 그리기만 한다.
  // 앱에서는 PetBridge.scene(), 미리보기에서는 window.__SCENE__ 로 받는다.
  var SCENE = (function () {
    try {
      if (window.PetBridge && window.PetBridge.scene) {
        var j = JSON.parse(window.PetBridge.scene());
        if (j && j.ok) return j;
      }
    } catch (e) { /* 아래 기본값 */ }
    return window.__SCENE__ || null;
  })();
  if (!SCENE || !SCENE.layout) { fail('마을 배치를 러스트 엔진에서 받지 못했습니다'); return; }
  var L = SCENE.layout;
  var CHEST = SCENE.chest;
  function polar(a, r) { return [Math.sin(a) * r, Math.cos(a) * r]; }

  var G = L.ground;                    // 대지(둥근 사각형)
  var GX0 = G.x0, GX1 = G.x1, GZ = G.z;
  var GCX = (GX0 + GX1) / 2;           // 대지 가운데 x
  var VILLAGE_R = L.village.radius;    // 둥근 마을 판
  var WORLD_R = Math.max(GX1 - GX0, GZ * 2) / 2; // 카메라·이동 한계용 대략 크기
  var HOUSE_R = L.houses.length ? Math.hypot(L.houses[0].pos[0], L.houses[0].pos[1]) : 13.6;
  var PARK_R = L.park.radius;          // 가운데 공원 잔디 반지름
  var WALKWAY_R = L.park.walkway;      // 공원 둘레 산책로
  var PG_ANGLE = L.playground.angle;   // 놀이터 방향
  var PG_X = L.playground.center[0];
  var PG_Z = L.playground.center[1];
  var PG_SCALE = L.playground.scale;
  var TR = L.track;                    // 서쪽 타원 트랙
  var TRACK_W = TR.halfWidth;
  var LANE_OFFSET = TR.lane;
  var ST = L.street;                   // 동쪽 상가 거리
  var BLDS = L.buildings || [];        // 건물 17채의 벽·문·창·가구 (layout.rs)
  var houseAngles = L.houses.map(function (h) { return h.angle; });
  var houses = [];
  function angleGap(a, b) {
    var d = ((a - b) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2);
    return Math.min(d, Math.PI * 2 - d);
  }

  // 로봇 10마리의 몸 색과 같은 순서 — 집 지붕도 주인 색을 쓴다.
  var PET_COLORS = [
    0xffacc4, 0xffa858, 0x7ac4fa, 0xdec29a, 0xb8b0e8,
    0x8cdcaa, 0x98a6c4, 0xff96b8, 0xacd6be, 0xf2ce9c
  ];

  function mat(color, o) {
    o = o || {};
    return new T.MeshStandardMaterial({
      color: color,
      roughness: o.rough !== undefined ? o.rough : 0.82,
      metalness: o.metal !== undefined ? o.metal : 0.05,
      emissive: o.emissive !== undefined ? o.emissive : 0x000000,
      emissiveIntensity: o.emissiveIntensity !== undefined ? o.emissiveIntensity : 1,
      transparent: !!o.transparent,
      opacity: o.opacity !== undefined ? o.opacity : 1,
      flatShading: !!o.flat,
      side: o.side || T.FrontSide
    });
  }

  function box(parent, w, h, d, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(boxGeo(w, h, d), o.material || mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = !o.noShadow;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  }
  function rbox(parent, w, h, d, r, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(roundedBoxGeo(w, h, d, r), o.material || mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = true;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  }
  function cyl(parent, rt, rb, h, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(cylGeo(rt, rb, h, o.seg || 18), o.material || mat(color, o));
    m.position.set(x, y, z);
    if (o.rx) m.rotation.x = o.rx;
    if (o.ry) m.rotation.y = o.ry;
    if (o.rz) m.rotation.z = o.rz;
    m.castShadow = !o.noShadow;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  }
  function sph(parent, r, color, x, y, z, o) {
    o = o || {};
    var m = new T.Mesh(sphereGeo(r), o.material || mat(color, o));
    m.position.set(x, y, z);
    if (o.scaleY) m.scale.y = o.scaleY;
    m.castShadow = !o.noShadow;
    m.receiveShadow = true;
    parent.add(m);
    return m;
  }
  function dropShadow(parent, size, y) {
    var m = new T.Mesh(new T.PlaneGeometry(size, size),
      new T.MeshBasicMaterial({ color: 0xffffff, map: shadowTex, transparent: true, depthWrite: false, opacity: 0.7 }));
    m.rotation.x = -Math.PI / 2;
    m.position.y = (y === undefined ? 0.025 : y);
    parent.add(m);
    return m;
  }

  // ---------------------------------------------------------------- 땅
  var ground = new T.Group();
  scene.add(ground);

  /** 둥근 사각형 모양 — 대지·트랙·무대에 쓴다. */
  function roundRectShape(hx, hz, r) {
    var s = new T.Shape();
    s.moveTo(-hx + r, -hz);
    s.lineTo(hx - r, -hz);
    s.absarc(hx - r, -hz + r, r, -Math.PI / 2, 0, false);
    s.lineTo(hx, hz - r);
    s.absarc(hx - r, hz - r, r, 0, Math.PI / 2, false);
    s.lineTo(-hx + r, hz);
    s.absarc(-hx + r, hz - r, r, Math.PI / 2, Math.PI, false);
    s.lineTo(-hx, -hz + r);
    s.absarc(-hx + r, -hz + r, r, Math.PI, Math.PI * 1.5, false);
    return s;
  }

  /** 타원 고리 모양 — 트랙 주로·차선에 쓴다. */
  function ellipseRingShape(ax, az, width) {
    var s = new T.Shape();
    s.absellipse(0, 0, ax, az, 0, Math.PI * 2, false, 0);
    var hole = new T.Path();
    hole.absellipse(0, 0, Math.max(0.05, ax - width), Math.max(0.05, az - width), 0, Math.PI * 2, true, 0);
    s.holes.push(hole);
    return s;
  }

  /** 모양 지오메트리의 UV 를 월드 좌표 기준으로 다시 깐다(흙 텍스처가 늘어나지 않게). */
  function groundUv(geo, scale) {
    var pos = geo.attributes.position;
    var uv = new Float32Array(pos.count * 2);
    for (var i = 0; i < pos.count; i++) {
      uv[i * 2] = pos.getX(i) * scale;
      uv[i * 2 + 1] = pos.getY(i) * scale;
    }
    geo.setAttribute('uv', new T.BufferAttribute(uv, 2));
    return geo;
  }

  /** 마을·트랙·상점이 함께 쓰는 흙 텍스처(한 장으로 이어져 보이게). */
  var groundTex = (function () {
    var c = document.createElement('canvas');
    c.width = c.height = 512;
    var g = c.getContext('2d');
    g.fillStyle = '#e7cfa4';
    g.fillRect(0, 0, 512, 512);
    for (var i = 0; i < 2600; i++) {
      var x = Math.random() * 512;
      var y = Math.random() * 512;
      var r = 0.6 + Math.random() * 2.0;
      g.fillStyle = Math.random() < 0.5 ? 'rgba(197,166,117,0.34)' : 'rgba(255,247,226,0.34)';
      g.beginPath();
      g.arc(x, y, r, 0, 6.283);
      g.fill();
    }
    var tex = new T.CanvasTexture(c);
    tex.wrapS = tex.wrapT = T.RepeatWrapping;
    tex.repeat.set(1, 1);
    return tex;
  })();

  /** 둥근 사각형(x0..x1, -hz..hz) — 대지·광장에 쓴다. */
  function roundRect(x0, x1, hz, r) {
    var cx = (x0 + x1) / 2;
    var shape = roundRectShape((x1 - x0) / 2, hz, r);
    var geo = new T.ShapeGeometry(shape, 24);
    geo.translate(cx, 0, 0);
    return geo;
  }

  /** 땅에 눕힌 평면 메시(ShapeGeometry 는 XY 평면 → x 그대로, y → -z). */
  function flat(geo, material, y) {
    var m = new T.Mesh(geo, material);
    m.rotation.x = -Math.PI / 2;
    m.position.y = y;
    m.receiveShadow = true;
    ground.add(m);
    return m;
  }

  (function groundPlates() {
    // 대지 — 왼쪽 트랙부터 오른쪽 상가까지 담는 둥근 사각형 잔디
    flat(roundRect(GX0 - 0.6, GX1 + 0.6, GZ + 0.6, G.corner + 0.6), mat(0xdcc197, { rough: 0.95 }), 0.0);
    flat(groundUv(roundRect(GX0, GX1, GZ, G.corner), 0.09), mat(0xa9cf7f, { rough: 0.98 }), 0.004);

    // 둥근 마을 판 — 흙바닥
    flat(groundUv(new T.CircleGeometry(VILLAGE_R, 160), 0.09),
      new T.MeshStandardMaterial({ color: 0xe9cfa2, map: groundTex, roughness: 0.97, metalness: 0.02 }), 0.008);
    var edge = new T.Mesh(new T.TorusGeometry(VILLAGE_R, 0.09, 6, 160), mat(0xd6bd95, { rough: 0.9 }));
    edge.rotation.x = Math.PI / 2;
    edge.position.y = 0.02;
    ground.add(edge);

    // 집 고리를 따라 도는 흙길(집 앞마당)
    flat(new T.RingGeometry(HOUSE_R - 2.4, HOUSE_R - 1.5, 160), mat(0xe6cfa6, { rough: 0.95 }), 0.012);

    // 서쪽 길 — 마을 → 트랙 결승선
    var fin = TR.finish;
    var roadMat = new T.MeshStandardMaterial({ color: 0xe4c795, map: groundTex, roughness: 0.96, metalness: 0.02 });
    var wLen = (-WALKWAY_R) - (fin[0] + TRACK_W);
    var west = new T.Mesh(groundUv(new T.PlaneGeometry(wLen, 2.4), 0.28), roadMat);
    west.rotation.x = -Math.PI / 2;
    west.position.set((-WALKWAY_R + fin[0] + TRACK_W) / 2, 0.011, 0);
    west.receiveShadow = true;
    ground.add(west);

    // 동쪽 길 — 마을 → 상가 거리
    var eLen = ST.x0 - WALKWAY_R + 0.5;
    var east = new T.Mesh(groundUv(new T.PlaneGeometry(eLen, 2.4), 0.28), roadMat);
    east.rotation.x = -Math.PI / 2;
    east.position.set((ST.x0 + WALKWAY_R) / 2, 0.011, 0);
    east.receiveShadow = true;
    ground.add(east);

    // 상가 앞 광장 — 상점 줄을 따라 길게
    flat(roundRect(ST.x0, ST.x1, ST.z, 1.6), mat(0xeedcbc, { rough: 0.9 }), 0.014);

    // 트랙 마당 — 타원 둘레 흙
    var yard = new T.Shape();
    yard.absellipse(0, 0, TR.ax + TRACK_W + 1.4, TR.az + TRACK_W + 1.4, 0, Math.PI * 2, false, 0);
    var yardGeo = new T.ShapeGeometry(yard, 96);
    yardGeo.translate(TR.cx, -TR.cz, 0);
    flat(groundUv(yardGeo, 0.09), new T.MeshStandardMaterial({ color: 0xf0ddb6, map: groundTex, roughness: 0.97 }), 0.009);
  })();

  // 공원 잔디
  (function parkLawn() {
    var lawn = new T.Mesh(new T.CircleGeometry(PARK_R, 80), mat(0x86c468, { rough: 0.95 }));
    lawn.rotation.x = -Math.PI / 2;
    lawn.position.y = 0.022;
    lawn.receiveShadow = true;
    ground.add(lawn);

    var edge = new T.Mesh(new T.TorusGeometry(PARK_R - 0.03, 0.06, 6, 100), mat(0x6fae57, { rough: 0.95 }));
    edge.rotation.x = Math.PI / 2;
    edge.position.y = 0.03;
    ground.add(edge);

    for (var i = 0; i < 18; i++) {
      var a = Math.random() * Math.PI * 2;
      var r = 0.9 + Math.random() * (PARK_R - 1.25);
      var tx = Math.sin(a) * r;
      var tz = Math.cos(a) * r;
      if (Math.hypot(tx - PG_X, tz - PG_Z) < 2.35) continue;
      var tuft = new T.Mesh(new T.ConeGeometry(0.05, 0.075, 5), mat(0x74b558, { rough: 1 }));
      tuft.position.set(tx, 0.035, tz);
      tuft.receiveShadow = true;
      ground.add(tuft);
    }
  })();

  // 분수 광장
  (function plaza() {
    var p = new T.Mesh(new T.RingGeometry(1.06, 1.72, 60), mat(0xecd9b6, { rough: 0.93 }));
    p.rotation.x = -Math.PI / 2;
    p.position.y = 0.024;
    p.receiveShadow = true;
    ground.add(p);
    var edge = new T.Mesh(new T.TorusGeometry(1.72, 0.035, 6, 72), mat(0xd6bd95, { rough: 0.9 }));
    edge.rotation.x = Math.PI / 2;
    edge.position.y = 0.03;
    ground.add(edge);
  })();

  // 공원 둘레 산책로 — 링 지오메트리 각도는 (방위 - 90°)
  (function ringWalk() {
    var gap = 0.0;
    var ring = new T.Mesh(
      new T.RingGeometry(WALKWAY_R - 0.42, WALKWAY_R + 0.42, 128, 1, 0, Math.PI * 2),
      mat(0xe6cfa6, { rough: 0.95 })
    );
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = 0.015;
    ring.receiveShadow = true;
    ground.add(ring);

    for (var i = 0; i < 44; i++) {
      var a = (i / 44) * Math.PI * 2;
      [WALKWAY_R - 0.45, WALKWAY_R + 0.45].forEach(function (rr) {
        var st = new T.Mesh(cylGeo(0.045, 0.05, 0.035, 5), mat(0xf0e2c6));
        st.position.set(Math.sin(a) * rr, 0.02, Math.cos(a) * rr);
        ground.add(st);
      });
    }
  })();

  // 집으로 이어지는 산책로
  (function radialWalks() {
    for (var i = 0; i < 10; i++) {
      var a = (18 + i * 36) * Math.PI / 180;
      if (angleGap(a, PG_ANGLE) < 0.3) continue; // 놀이터 앞은 비움
      var inner = WALKWAY_R + 0.4;
      var outer = HOUSE_R - 1.0;
      var len = outer - inner;
      var p = new T.Mesh(new T.PlaneGeometry(0.72, len), mat(0xe6cfa6, { rough: 0.95 }));
      p.rotation.x = -Math.PI / 2;
      p.rotation.z = -a;
      var mr = inner + len / 2;
      p.position.set(Math.sin(a) * mr, 0.015, Math.cos(a) * mr);
      p.receiveShadow = true;
      ground.add(p);
      for (var k = 0; k < 3; k++) {
        var rr = inner + 0.45 + k * (len - 0.9) / 2;
        [-0.45, 0.45].forEach(function (off) {
          var st = new T.Mesh(cylGeo(0.052, 0.055, 0.025, 6), mat(0xf0e2c6));
          st.position.set(Math.sin(a) * rr + Math.cos(a) * off, 0.018, Math.cos(a) * rr - Math.sin(a) * off);
          st.receiveShadow = true;
          ground.add(st);
        });
      }
    }
  })();

  // ---------------------------------------------------------------- 분수
  var fountain = new T.Group();
  scene.add(fountain);
  (function buildFountain() {
    var stone = mat(0xf2e8d5, { rough: 0.8 });
    var stoneDark = mat(0xd8c3a2, { rough: 0.86 });
    var waterMat = new T.MeshStandardMaterial({
      color: 0x9ed9e8, roughness: 0.14, metalness: 0.42, transparent: true, opacity: 0.9
    });

    cyl(fountain, 1.02, 1.06, 0.24, null, 0, 0.12, 0, { material: stone, seg: 44 });
    var rimT = new T.Mesh(new T.TorusGeometry(1.03, 0.075, 10, 48), stoneDark);
    rimT.rotation.x = Math.PI / 2;
    rimT.position.y = 0.245;
    rimT.castShadow = true;
    fountain.add(rimT);

    var water = new T.Mesh(new T.CircleGeometry(0.96, 44), waterMat);
    water.rotation.x = -Math.PI / 2;
    water.position.y = 0.25;
    fountain.add(water);
    fountain.userData.water = water;

    var ripples = [];
    for (var i = 0; i < 2; i++) {
      var rp = new T.Mesh(new T.TorusGeometry(0.45 + i * 0.3, 0.012, 6, 48),
        new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.5 }));
      rp.rotation.x = Math.PI / 2;
      rp.position.y = 0.255;
      fountain.add(rp);
      ripples.push(rp);
    }
    fountain.userData.ripples = ripples;

    cyl(fountain, 0.16, 0.24, 0.4, null, 0, 0.45, 0, { material: stoneDark, seg: 22 });
    cyl(fountain, 0.46, 0.3, 0.12, null, 0, 0.68, 0, { material: stone, seg: 30 });
    var bowlWater = new T.Mesh(new T.CircleGeometry(0.41, 30), waterMat);
    bowlWater.rotation.x = -Math.PI / 2;
    bowlWater.position.y = 0.745;
    fountain.add(bowlWater);

    cyl(fountain, 0.05, 0.06, 0.26, null, 0, 0.87, 0, { material: stoneDark, seg: 14 });
    var jet = new T.Mesh(cylGeo(0.02, 0.035, 0.36, 8),
      new T.MeshStandardMaterial({ color: 0xeffbff, roughness: 0.08, metalness: 0.35, transparent: true, opacity: 0.7 }));
    jet.position.y = 1.2;
    fountain.add(jet);
    fountain.userData.jet = jet;

    var drops = new T.Group();
    for (var d = 0; d < 16; d++) {
      var a = d / 16 * Math.PI * 2;
      var drop = new T.Mesh(sphereGeo(0.034), new T.MeshBasicMaterial({ color: 0xf2fdff, transparent: true, opacity: 0.9 }));
      drop.position.set(Math.cos(a) * (0.34 + (d % 2) * 0.06), 1.04 + (d % 3) * 0.06, Math.sin(a) * (0.34 + (d % 2) * 0.06));
      drops.add(drop);
    }
    fountain.add(drops);
    fountain.userData.drops = drops;
  })();

  // ---------------------------------------------------------------- 나무 · 벤치 · 가로등
  function makeTree(x, z, s) {
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.scale.setScalar(s);
    var trunk = cyl(g, 0.075, 0.105, 0.68, 0x9a6a45, 0, 0.34, 0, { seg: 10, rough: 0.95 });
    trunk.rotation.z = 0.03;
    var leaf1 = mat(0x5fae5a, { flat: true, rough: 0.9 });
    var leaf2 = mat(0x4f9c4c, { flat: true, rough: 0.9 });
    var l1 = new T.Mesh(new T.IcosahedronGeometry(0.54, 0), leaf1);
    l1.position.set(0, 0.98, 0);
    l1.castShadow = true;
    g.add(l1);
    var l2 = new T.Mesh(new T.IcosahedronGeometry(0.4, 0), leaf2);
    l2.position.set(0.27, 0.8, 0.12);
    l2.castShadow = true;
    g.add(l2);
    var l3 = new T.Mesh(new T.IcosahedronGeometry(0.37, 0), leaf1);
    l3.position.set(-0.25, 0.82, -0.16);
    l3.castShadow = true;
    g.add(l3);
    dropShadow(g, 1.5, 0.026);
    scene.add(g);
    return g;
  }
  // 나무 — 러스트가 정한 자리(충돌 판단과 같은 목록). 크기는 충돌 반지름보다 조금 크게.
  L.trees.forEach(function (p) { makeTree(p[0], p[1], p[2] * 1.6); });

  function makeBench(x, z, ry) {
    var g = new T.Group();
    g.position.set(x, 0, z);
    g.rotation.y = ry;
    var wood = mat(0xc08a55, { rough: 0.88 });
    var wood2 = mat(0xa97745, { rough: 0.9 });
    var frame = mat(0x585049, { metal: 0.5, rough: 0.5 });
    rbox(g, 1.0, 0.07, 0.36, 0.02, null, 0, 0.42, 0, { material: wood });
    rbox(g, 0.98, 0.3, 0.06, 0.02, null, 0, 0.58, -0.16, { material: wood2, rx: -0.12 });
    [-0.4, 0.4].forEach(function (sx) {
      box(g, 0.06, 0.4, 0.32, null, sx, 0.2, 0, { material: frame });
      box(g, 0.05, 0.42, 0.05, null, sx, 0.62, -0.18, { material: frame, rx: -0.12 });
    });
    dropShadow(g, 1.4, 0.026);
    scene.add(g);
    return g;
  }
  L.benches.forEach(function (b) { makeBench(b[0], b[1], b[2]); });

  function makeLamp(x, z, h) {
    var g = new T.Group();
    g.position.set(x, 0, z);
    var pole = mat(0x6b5a49, { metal: 0.55, rough: 0.5 });
    cyl(g, 0.045, 0.06, h, null, 0, h / 2, 0, { material: pole, seg: 10 });
    cyl(g, 0.105, 0.135, 0.07, null, 0, 0.035, 0, { material: pole, seg: 12 });
    var globe = new T.Mesh(sphereGeo(0.15),
      new T.MeshStandardMaterial({ color: 0xfff0c8, emissive: 0xffc45e, emissiveIntensity: 1.25, roughness: 0.32 }));
    globe.position.y = h + 0.09;
    g.add(globe);
    g.userData.globe = globe;
    var cap = new T.Mesh(new T.ConeGeometry(0.15, 0.1, 12), pole);
    cap.position.y = h + 0.25;
    cap.castShadow = true;
    g.add(cap);
    dropShadow(g, 0.75, 0.026);
    scene.add(g);
    return g;
  }
  // 가로등 — 밤에 켜진다(낮밤은 러스트가 정한다).
  var lamps = [];
  L.lamps.forEach(function (p) {
    var r = Math.hypot(p[0], p[1]);
    lamps.push(makeLamp(p[0], p[1], r > VILLAGE_R ? 2.2 : 1.6));
  });

  // 공원 꽃밭
  (function flowers() {
    var colors = [0xff9db5, 0xffd166, 0xfff8f0, 0xc79bf0, 0xff8f6b];
    for (var i = 0; i < 18; i++) {
      var a = Math.random() * Math.PI * 2;
      var r = PARK_R - 0.3 - Math.random() * 1.1;
      if (r < 1.9) continue;
      var cx = Math.sin(a) * r;
      var cz = Math.cos(a) * r;
      if (Math.hypot(cx - PG_X, cz - PG_Z) < 2.3) continue;
      for (var k = 0; k < 3; k++) {
        var s = new T.Mesh(sphereGeo(0.036),
          new T.MeshStandardMaterial({ color: colors[(i + k) % colors.length], roughness: 0.8 }));
        s.position.set(cx + (Math.random() - 0.5) * 0.2, 0.065 + Math.random() * 0.03, cz + (Math.random() - 0.5) * 0.2);
        ground.add(s);
      }
    }
  })();

  // 마을 바깥 잔디 포기 · 자갈
  (function scatter() {
    for (var i = 0; i < 120; i++) {
      var a = Math.random() * Math.PI * 2;
      var r = WALKWAY_R + 1.2 + Math.random() * (HOUSE_R - WALKWAY_R - 4.0);
      var x = Math.sin(a) * r;
      var z = Math.cos(a) * r;
      if (Math.hypot(x - PG_X, z - PG_Z) < 2.55) continue;
      if (Math.random() < 0.55) {
        var tuft = new T.Mesh(new T.ConeGeometry(0.045, 0.07, 5), mat(0x9dbb6c, { rough: 1 }));
        tuft.position.set(x, 0.035, z);
        ground.add(tuft);
      } else {
        var pebble = new T.Mesh(sphereGeo(0.055), mat(0xcdb795, { rough: 0.95 }));
        pebble.scale.y = 0.55;
        pebble.position.set(x, 0.02, z);
        ground.add(pebble);
      }
    }
  })();

  // ---------------------------------------------------------------- 놀이터
  var playground = new T.Group();
  playground.position.set(PG_X, 0, PG_Z);
  playground.rotation.y = PG_ANGLE + Math.PI;
  playground.scale.setScalar(PG_SCALE);
  scene.add(playground);

  (function buildPlayground() {
    var sand = new T.Mesh(new T.CircleGeometry(2.06, 56), mat(0xf7e5bd, { rough: 0.98 }));
    sand.rotation.x = -Math.PI / 2;
    sand.position.y = 0.028;
    sand.receiveShadow = true;
    playground.add(sand);
    var sandEdge = new T.Mesh(new T.TorusGeometry(2.06, 0.06, 6, 64), mat(0xdfc398, { rough: 0.95 }));
    sandEdge.rotation.x = Math.PI / 2;
    sandEdge.position.y = 0.035;
    playground.add(sandEdge);

    // 알록달록 낮은 울타리 (공원 쪽 입구는 비움)
    var fenceColors = [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef];
    for (var i = 0; i < 24; i++) {
      var a = i / 24 * Math.PI * 2;
      if (Math.abs(((a + Math.PI * 3) % (Math.PI * 2)) - Math.PI) > Math.PI - 0.42) continue;
      var post = new T.Mesh(cylGeo(0.042, 0.05, 0.34, 8), mat(fenceColors[i % fenceColors.length], { rough: 0.7 }));
      post.position.set(Math.sin(a) * 2.08, 0.19, Math.cos(a) * 2.08);
      post.castShadow = true;
      playground.add(post);
      var cap = new T.Mesh(sphereGeo(0.055), mat(0xfff7e6, { rough: 0.7 }));
      cap.position.set(Math.sin(a) * 2.08, 0.37, Math.cos(a) * 2.08);
      playground.add(cap);
    }

    // ---- 미끄럼틀
    var slide = new T.Group();
    slide.position.set(-1.06, 0, -0.5);
    slide.rotation.y = 0.08;
    playground.add(slide);
    var red = mat(0xf07a63, { rough: 0.55, metal: 0.16 });
    var yellow = mat(0xffd166, { rough: 0.5, metal: 0.18 });
    var mint = mat(0x86d3b0, { rough: 0.55, metal: 0.1 });
    var cream = mat(0xfff3d8, { rough: 0.7 });

    [[-0.3, -0.3], [0.3, -0.3], [-0.3, 0.3], [0.3, 0.3]].forEach(function (p2) {
      box(slide, 0.075, 1.05, 0.075, null, p2[0], 0.525, p2[1], { material: red });
    });
    rbox(slide, 0.78, 0.08, 0.78, 0.03, null, 0, 1.06, 0, { material: mint });
    box(slide, 0.8, 0.06, 0.06, null, 0, 1.46, -0.34, { material: red });
    [-0.36, 0.36].forEach(function (sx) {
      box(slide, 0.06, 0.06, 0.68, null, sx, 1.46, 0, { material: red });
      box(slide, 0.05, 0.42, 0.05, null, sx, 1.27, -0.32, { material: red });
      box(slide, 0.05, 0.42, 0.05, null, sx, 1.27, 0.10, { material: red });
    });
    box(slide, 0.88, 0.05, 0.88, null, 0, 1.62, 0, { material: mat(0xff9d8a, { rough: 0.6 }) });
    box(slide, 0.9, 0.02, 0.9, null, 0, 1.585, 0, { material: cream });

    [-0.26, 0.26].forEach(function (sx) {
      box(slide, 0.06, 1.05, 0.06, null, sx, 0.52, -0.42, { material: red });
    });
    for (var st = 0; st < 4; st++) {
      box(slide, 0.56, 0.045, 0.12, null, 0, 0.2 + st * 0.24, -0.42, { material: cream });
    }

    var chuteLen = 1.5;
    var chuteAng = 0.64;
    rbox(slide, chuteLen, 0.07, 0.6, 0.03, null,
      0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.02 - Math.sin(chuteAng) * chuteLen / 2, 0,
      { material: yellow, rz: -chuteAng });
    [-0.3, 0.3].forEach(function (sz) {
      rbox(slide, chuteLen, 0.13, 0.05, 0.02, null,
        0.38 + Math.cos(chuteAng) * chuteLen / 2, 1.09 - Math.sin(chuteAng) * chuteLen / 2, sz,
        { material: red, rz: -chuteAng });
    });
    cyl(slide, 0.3, 0.34, 0.08, null, 0.38 + Math.cos(chuteAng) * chuteLen, 0.05, 0,
      { material: mat(0xf7e2b8, { rough: 0.9 }), seg: 18 });
    dropShadow(slide, 2.4, 0.032);

    // ---- 시소
    var seesaw = new T.Group();
    seesaw.position.set(0.18, 0, -1.42);
    seesaw.rotation.y = -0.42;
    playground.add(seesaw);
    var blue = mat(0x7fb8f0, { rough: 0.55, metal: 0.18 });
    var fulcrum = new T.Mesh(cylGeo(0.13, 0.22, 0.32, 3), blue);
    fulcrum.rotation.y = Math.PI / 2;
    fulcrum.position.set(0, 0.16, 0);
    fulcrum.castShadow = true;
    seesaw.add(fulcrum);
    box(seesaw, 0.34, 0.05, 0.42, null, 0, 0.03, 0, { material: blue });
    var plank = new T.Mesh(boxGeo(1.9, 0.07, 0.26), yellow);
    plank.position.set(0, 0.38, 0);
    plank.rotation.z = 0.16;
    plank.castShadow = true;
    seesaw.add(plank);
    [-0.68, 0.68].forEach(function (sx, i2) {
      var seatTop = 0.38 - sx * 0.16;
      var pad = new T.Mesh(cylGeo(0.14, 0.14, 0.055, 14), mat(i2 === 0 ? 0xff9d8a : 0x8fd6b4, { rough: 0.6 }));
      pad.position.set(sx, seatTop + 0.04, 0);
      pad.rotation.z = 0.16;
      seesaw.add(pad);
      [-0.09, 0.09].forEach(function (off) {
        var handle = new T.Mesh(cylGeo(0.018, 0.018, 0.22, 6), mat(0x585049, { metal: 0.6 }));
        handle.position.set(sx + off, seatTop + 0.16, 0);
        seesaw.add(handle);
      });
      var grip = new T.Mesh(cylGeo(0.022, 0.022, 0.2, 6), mat(0xffd166, { rough: 0.55 }));
      grip.rotation.z = Math.PI / 2;
      grip.position.set(sx, seatTop + 0.27, 0);
      seesaw.add(grip);
    });
    dropShadow(seesaw, 2.1, 0.03);

    // ---- 회전판
    var merry = new T.Group();
    merry.position.set(1.12, 0, 0.62);
    playground.add(merry);
    cyl(merry, 0.6, 0.66, 0.14, null, 0, 0.1, 0, { material: mat(0xc7a9ef, { rough: 0.5, metal: 0.2 }), seg: 26 });
    cyl(merry, 0.68, 0.68, 0.045, null, 0, 0.19, 0, { material: mat(0xfff4dc, { rough: 0.5 }), seg: 26 });
    var spin = new T.Group();
    spin.position.y = 0.21;
    merry.add(spin);
    cyl(spin, 0.05, 0.06, 0.8, null, 0, 0.42, 0, { material: mat(0x8e7fb8, { metal: 0.5 }), seg: 10 });
    var canopyCols = [0xff9d8a, 0xfff3d8, 0xffd166, 0xfff3d8, 0x8fd6b4, 0xfff3d8];
    for (var cw = 0; cw < 6; cw++) {
      var wedge = new T.Mesh(
        new T.ConeGeometry(0.82, 0.3, 6, 1, false, cw / 6 * Math.PI * 2, Math.PI * 2 / 6),
        mat(canopyCols[cw], { rough: 0.55 })
      );
      wedge.position.y = 0.92;
      wedge.castShadow = true;
      spin.add(wedge);
    }
    var canopyRing = new T.Mesh(new T.TorusGeometry(0.5, 0.022, 6, 24), mat(0xffd166));
    canopyRing.rotation.x = Math.PI / 2;
    canopyRing.position.y = 0.78;
    spin.add(canopyRing);
    var top = new T.Mesh(sphereGeo(0.075), mat(0xffd166));
    top.position.y = 1.12;
    spin.add(top);
    for (var s2 = 0; s2 < 5; s2++) {
      var ang = s2 / 5 * Math.PI * 2;
      var bar = new T.Mesh(cylGeo(0.02, 0.02, 0.8, 6), mat(0xd8d0e4, { metal: 0.6 }));
      bar.position.set(Math.sin(ang) * 0.52, 0.4, Math.cos(ang) * 0.52);
      spin.add(bar);
      var seat = new T.Mesh(cylGeo(0.12, 0.1, 0.11, 12),
        mat([0xffd166, 0x8fd6b4, 0x9fc2f2, 0xff9d8a, 0xc7a9ef][s2], { rough: 0.6 }));
      seat.position.set(Math.sin(ang) * 0.52, 0.12, Math.cos(ang) * 0.52);
      seat.castShadow = true;
      spin.add(seat);
      var hop = new T.Mesh(sphereGeo(0.03), new T.MeshBasicMaterial({ color: 0xfff3cf }));
      hop.position.set(Math.sin(ang) * 0.64, 0.66, Math.cos(ang) * 0.64);
      spin.add(hop);
    }
    merry.userData.spin = spin;
    playground.userData.spin = spin;
    dropShadow(merry, 2.2, 0.03);

    // ---- 점프 발판 3개
    var padColors = [0xff8f6b, 0x7ecf9c, 0x86b6f2];
    [[-1.32, 0.98], [-1.62, 0.34], [-0.72, 1.4]].forEach(function (p2, i3) {
      var pad = new T.Group();
      pad.position.set(p2[0], 0, p2[1]);
      playground.add(pad);
      cyl(pad, 0.29, 0.32, 0.09, null, 0, 0.07, 0, { material: mat(padColors[i3], { rough: 0.55 }), seg: 22 });
      var topd = new T.Mesh(cylGeo(0.23, 0.23, 0.03, 22),
        new T.MeshStandardMaterial({ color: padColors[i3], roughness: 0.35, emissive: padColors[i3], emissiveIntensity: 0.28 }));
      topd.position.y = 0.125;
      pad.add(topd);
      var ring2 = new T.Mesh(new T.TorusGeometry(0.29, 0.016, 6, 26), new T.MeshBasicMaterial({ color: 0xfff6dd }));
      ring2.rotation.x = Math.PI / 2;
      ring2.position.y = 0.13;
      pad.add(ring2);
      var spring = new T.Mesh(cylGeo(0.06, 0.06, 0.05, 10), mat(0xb9b0c6, { metal: 0.6 }));
      spring.position.y = 0.03;
      pad.add(spring);
    });

    // ---- 모래 놀이 (작은 양동이 · 삽 · 공)
    var bucket = new T.Mesh(cylGeo(0.13, 0.1, 0.17, 12), mat(0x8fd6b4, { rough: 0.6 }));
    bucket.position.set(1.62, 0.12, -0.78);
    bucket.castShadow = true;
    playground.add(bucket);
    var spade = new T.Mesh(boxGeo(0.05, 0.02, 0.26), mat(0xffd166));
    spade.position.set(-0.28, 0.045, 1.62);
    spade.rotation.y = 0.6;
    playground.add(spade);
    var ball = new T.Mesh(sphereGeo(0.14), mat(0xff9d8a, { rough: 0.45 }));
    ball.position.set(0.62, 0.16, 1.55);
    ball.castShadow = true;
    playground.add(ball);
    var ballStripe = new T.Mesh(new T.TorusGeometry(0.12, 0.03, 6, 18), mat(0xfff4dc, { rough: 0.5 }));
    ballStripe.position.copy(ball.position);
    ballStripe.rotation.x = Math.PI / 2;
    playground.add(ballStripe);

    // 놀이터 옆 나무 (울타리 바깥)
    var smallTree = new T.Group();
    smallTree.position.set(2.05, 0, -1.85);
    cyl(smallTree, 0.06, 0.08, 0.5, 0x9a6a45, 0, 0.25, 0, { seg: 8 });
    var lf1 = new T.Mesh(new T.IcosahedronGeometry(0.36, 0), mat(0x5fae5a, { flat: true }));
    lf1.position.y = 0.68;
    lf1.castShadow = true;
    smallTree.add(lf1);
    var lf2 = new T.Mesh(new T.IcosahedronGeometry(0.26, 0), mat(0x4f9c4c, { flat: true }));
    lf2.position.set(0.2, 0.56, 0.1);
    lf2.castShadow = true;
    smallTree.add(lf2);
    playground.add(smallTree);
    dropShadow(smallTree, 1.1, 0.03);
  })();

  // ---------------------------------------------------------------- 개인 보금자리 10채 (8m × 7m)
  // 벽·문(2.6m)·창·가구 좌표는 러스트(layout.rs)가 정한다 — 화면은 그대로 그린다.
  var houseGroup = new T.Group();
  scene.add(houseGroup);

  function disposeTree(obj) {
    obj.traverse(function (o) {
      if (o.geometry) o.geometry.dispose();
      if (o.material) {
        if (o.material.map) o.material.map.dispose();
        o.material.dispose();
      }
    });
  }

  var FURN_COLOR = {
    bed: 0xf3d9a8, shelf: 0xd8e0c8, kitchen: 0xe6ddcd, tv: 0xcfd8ee, piano: 0xbfa9c9,
    chair: 0xa8c6b0, counter: 0xe8d3ae, atm: 0xb9cfe4, desk: 0xc9a878, safe: 0x9aa7b4,
    vault: 0x8e9aa8, machine: 0x9fb0c8, conveyor: 0x5d6a7c, warehouse: 0xd9b382, packing: 0xd9b382
  };

  /** 가구·설비 한 개 — [cx,cz,angle,halfW,halfD,kind,height] 를 그대로 세운다. */
  function furniturePiece(parent, f) {
    var cx = f[0], cz = f[1], ang = f[2], hw = f[3], hd = f[4], kind = f[5], h = f[6] || 0.8;
    var g = new T.Group();
    g.position.set(cx, 0.24, cz);
    g.rotation.y = ang;
    parent.add(g);
    var col = FURN_COLOR[kind] !== undefined ? FURN_COLOR[kind] : 0xd8cfc0;
    rbox(g, hw * 2, h, hd * 2, 0.05, col, 0, h / 2, 0, { rough: 0.85 });
    if (kind === 'bed') {
      rbox(g, hw * 2 - 0.14, 0.22, hd * 2 - 0.14, 0.08, 0xfff6e6, 0, h + 0.08, 0, { rough: 0.9 });
      rbox(g, hw * 1.1, 0.16, hd * 0.5, 0.06, 0xffffff, 0, h + 0.24, hd * 0.55, { rough: 0.9 });
      box(g, hw * 2, h * 0.95, 0.08, 0x9a7654, 0, h / 2, -hd, { rough: 0.8 });
    } else if (kind === 'shelf') {
      for (var sh = 1; sh <= 3; sh++) {
        box(g, hw * 1.9, 0.05, hd * 1.8, 0xa88b62, 0, (h * sh) / 3.2, 0, { rough: 0.8 });
      }
      [-hw * 0.55, 0, hw * 0.55].forEach(function (sx, k) {
        sph(g, 0.11, [0xd9776a, 0xe8c46a, 0x8fc48a][k], sx, h + 0.12, 0, { rough: 0.7 });
      });
    } else if (kind === 'kitchen') {
      box(g, hw * 2 + 0.04, 0.07, hd * 2 + 0.04, 0xf7f1e6, 0, h + 0.02, 0, { rough: 0.6 });
      box(g, 0.36, 0.05, 0.3, 0x8fa4b8, -hw * 0.4, h + 0.06, 0, { metal: 0.7, rough: 0.3 });
      for (var kd = 0; kd < 3; kd++) {
        box(g, hw * 0.5, h * 0.6, 0.03, 0xe0d5c0, -hw * 0.55 + kd * hw * 0.55, h * 0.42, hd, { rough: 0.8 });
      }
    } else if (kind === 'tv') {
      box(g, hw * 1.7, h * 0.55, 0.05, 0x2a3140, 0, h * 0.72, hd * 0.85, { metal: 0.5, rough: 0.3 });
      var scr = new T.Mesh(new T.PlaneGeometry(hw * 1.55, h * 0.45),
        new T.MeshBasicMaterial({ color: 0x9fd6ff }));
      scr.position.set(0, h * 0.72, hd * 0.88);
      g.add(scr);
      g.userData.screen = scr;
    } else if (kind === 'piano') {
      rbox(g, hw * 2, 0.12, hd * 1.2, 0.03, 0x3a2f3c, 0, h * 0.72, hd * 0.1, { rough: 0.4 });
      box(g, hw * 1.7, 0.04, 0.16, 0xfffdf4, 0, h * 0.74, hd * 0.62, { rough: 0.5 });
      [-hw * 0.6, 0, hw * 0.6].forEach(function (sx) {
        box(g, 0.05, h * 0.72, 0.05, 0x3a2f3c, sx, h * 0.36, hd * 0.1, {});
      });
    } else if (kind === 'counter') {
      box(g, hw * 2 + 0.12, 0.09, hd * 2 + 0.12, 0xfdf6e6, 0, h + 0.03, 0, { rough: 0.55 });
      for (var cw = 1; cw <= 3; cw++) {
        var gx = -hw + (hw * 2 * cw) / 4;
        box(g, 0.05, 0.9, 0.05, 0xd8dde8, gx, h * 0.9, hd, { metal: 0.5 });
        box(g, hw * 0.5, 0.3, 0.04, 0xe9f4ff, gx, h * 1.15, hd, { rough: 0.2, metal: 0.1 });
      }
    } else if (kind === 'atm') {
      box(g, hw * 1.4, h * 0.45, 0.06, 0x24304a, 0, h * 0.85, hd * 0.9, { metal: 0.5 });
      box(g, hw * 1.0, 0.04, 0.02, 0x7fe0a0, 0, h * 0.62, hd * 0.95, {});
    } else if (kind === 'chair') {
      box(g, hw * 2, 0.14, hd * 1.2, 0x7fae8f, 0, h * 0.8, 0, { rough: 0.7 });
      box(g, 0.1, h * 0.9, hd * 1.2, 0x6d9c7e, 0, h * 0.5, -hd * 0.4, { rough: 0.7 });
    } else if (kind === 'desk') {
      box(g, hw * 2 + 0.06, 0.06, hd * 2 + 0.06, 0x7a5a3e, 0, h + 0.02, 0, { rough: 0.6 });
      box(g, 0.5, 0.34, 0.04, 0x2f5a44, 0, h + 0.24, -hd * 0.3, { rough: 0.6 });
    } else if (kind === 'safe' || kind === 'vault') {
      // 금고 벽·몸체 — 철판 느낌
      g.traverse(function (o) { if (o.isMesh && o.material && o.material.color) o.material.color.setHex(0x7d8794); });
      box(g, 0.06, 0.05, hd * 1.6, 0xd8dde8, hw, h * 0.6, 0, { metal: 0.7 });
    } else if (kind === 'conveyor') {
      box(g, hw * 2, 0.1, hd * 2, 0x2f3640, 0, h, 0, { metal: 0.4 });
      for (var rl = 0; rl < 7; rl++) {
        cyl(g, 0.07, 0.07, hd * 1.9, 0xd8dde8, -hw + 0.25 + rl * ((hw * 2 - 0.5) / 6), h + 0.08, 0, { rx: Math.PI / 2, metal: 0.6, seg: 8 });
      }
      for (var lg = 0; lg < 4; lg++) {
        box(g, 0.08, h, 0.08, 0x54606e, -hw + 0.2 + lg * ((hw * 2 - 0.4) / 3), h / 2, hd * 0.8, { metal: 0.4 });
      }
    } else if (kind === 'machine') {
      box(g, hw * 1.4, h * 0.4, 0.06, 0x2a3140, 0, h * 0.65, hd * 0.92, { metal: 0.4 });
      var ml = new T.Mesh(sphereGeo(0.07), new T.MeshBasicMaterial({ color: 0x7ee08a }));
      ml.position.set(hw * 0.6, h * 0.8, hd);
      g.add(ml);
      box(g, hw * 1.2, 0.1, hd * 1.4, 0xe6c07a, 0, h + 0.05, 0, { metal: 0.3 });
    } else if (kind === 'warehouse') {
      for (var ws = 1; ws <= 3; ws++) {
        box(g, hw * 1.9, 0.06, hd * 1.9, 0xb9885c, 0, (h * ws) / 3.4, 0, { rough: 0.9 });
        for (var wb = 0; wb < 3; wb++) {
          box(g, hw * 0.55, 0.42, hd * 0.55, [0xd8b07a, 0xc9a26a, 0xe0bd8a][wb], -hw * 0.6 + wb * hw * 0.6, (h * ws) / 3.4 + 0.24, 0, { rough: 0.9 });
        }
      }
    } else if (kind === 'packing') {
      box(g, hw * 2 + 0.05, 0.06, hd * 2 + 0.05, 0xf2e6cf, 0, h + 0.02, 0, { rough: 0.7 });
      for (var pb = 0; pb < 3; pb++) {
        box(g, 0.34, 0.26, 0.34, 0xc9a26a, -hw * 0.55 + pb * hw * 0.55, h + 0.19, 0, { rough: 0.9 });
      }
    }
    return g;
  }

  /** 평면도(spec)의 외벽·창·문틀을 세운다. 돌려주는 값: 벽 재질 목록(집이 비칠 때 쓴다). */
  function buildSpecWalls(g, spec, wallCol, o) {
    o = o || {};
    var H = spec.height;
    var mats = [];
    var wallMat = mat(wallCol, { rough: 0.86 });
    (spec.walls || []).forEach(function (w) {
      var m = box(g, w[3] * 2, H, w[4] * 2, null, w[0], 0.24 + H / 2, w[1], { material: wallMat });
      m.rotation.y = w[2];
      m.receiveShadow = true;
    });
    mats.push(wallMat);
    // 유리창 — 벽은 그대로 막혀 있고 창틀만 얹는다.
    var glassMat = new T.MeshStandardMaterial({
      color: 0xcfe8ff, transparent: true, opacity: 0.42, roughness: 0.12, metalness: 0.35, side: T.DoubleSide
    });
    (spec.windows || []).forEach(function (win) {
      var x = win[0], z = win[1], yaw = win[2], half = win[3], sill = win[4], h = win[5];
      var pane = box(g, half * 2, h, 0.07, null, x, 0.24 + sill + h / 2, z, { material: glassMat, noShadow: true });
      pane.rotation.y = yaw;
      box(g, half * 2 + 0.12, 0.07, 0.12, 0xfffdf6, x, 0.24 + sill - 0.02, z, {}).rotation.y = yaw;
      box(g, half * 2 + 0.12, 0.07, 0.12, 0xfffdf6, x, 0.24 + sill + h + 0.02, z, {}).rotation.y = yaw;
    });
    // 문틀 — 문은 비어 있고 기둥·상인방만
    var dmx = spec.doorMid[0], dmz = spec.doorMid[1];
    var fx = -Math.sin(spec.angle), fz = -Math.cos(spec.angle);
    var rx = Math.cos(spec.angle), rz = -Math.sin(spec.angle);
    var half = spec.door / 2;
    [-1, 1].forEach(function (s) {
      box(g, 0.16, 2.3, 0.16, 0xfff6e2, dmx + rx * s * (half + 0.08), 0.24 + 1.15, dmz + rz * s * (half + 0.08), { metal: 0.2, rough: 0.5 });
    });
    var lintel = box(g, spec.door + 0.4, 0.2, 0.18, 0xfff6e2, dmx, 0.24 + 2.36, dmz, { metal: 0.2, rough: 0.5 });
    lintel.rotation.y = spec.angle;
    return mats;
  }

  /**
   * 집 한 채 — **8m × 7m** 기본 집(현관 2.6m). 살림 단계에 따라 2층·테라스·울타리·날개·기둥·유리 탑이 더해진다.
   */
  function buildHouse(i, colorHex, tier) {
    var spec = BLDS[2 + i];
    var g = new T.Group();
    g.userData.houseOwner = i;
    houseGroup.add(g);
    var a = spec.angle;
    var owner = new T.Color(colorHex);
    var wall = owner.clone().lerp(new T.Color(0xfff8ec), 0.68);
    var roofCol = owner.clone().multiplyScalar(0.92);
    var H = spec.height;
    var w = spec.halfW * 2, d = spec.halfD * 2;

    // 기단 + 마당
    rbox(g, w + 1.1, 0.24, d + 1.1, 0.06, 0xe6d5b2, spec.cx, 0.12, spec.cz, { rough: 0.94 });
    rbox(g, w + 2.4, 0.05, d + 2.0, 0.03, 0xdfe8c8, spec.cx, 0.03, spec.cz, { rough: 0.96 });
    // 집 안 바닥
    box(g, w - 0.2, 0.05, d - 0.2, 0xf3e9d6, spec.cx, 0.245, spec.cz, { rough: 0.95 });

    var wallMats = buildSpecWalls(g, spec, wall, {});

    // 지붕 — 박공(두 장 + 삼각 박공벽)
    var roofG = new T.Group();
    roofG.position.set(spec.cx, 0, spec.cz);
    roofG.rotation.y = a;
    g.add(roofG);
    var roofH = 1.45 + Math.min(tier, 10) * 0.06;
    var rw = w + 0.9, rd = d + 0.9;
    var slant = Math.atan2(roofH, rd / 2);
    var roofMat = mat(roofCol, { rough: 0.62, side: T.DoubleSide });
    [-1, 1].forEach(function (s) {
      var panel = new T.Mesh(new T.BoxGeometry(rw, 0.16, Math.hypot(rd / 2, roofH)), roofMat);
      panel.position.set(0, 0.24 + H + roofH / 2, s * rd / 4);
      panel.rotation.x = s * slant;
      panel.castShadow = true;
      panel.receiveShadow = true;
      roofG.add(panel);
    });
    var shape = new T.Shape();
    shape.moveTo(-rw / 2, 0);
    shape.lineTo(rw / 2, 0);
    shape.lineTo(0, roofH);
    shape.lineTo(-rw / 2, 0);
    var gableGeo = new T.ShapeGeometry(shape);
    [-1, 1].forEach(function (s) {
      var end = new T.Mesh(gableGeo, mat(wall.clone().multiplyScalar(0.99), { rough: 0.9, side: T.DoubleSide }));
      end.position.set(0, 0.24 + H, s * (rd / 2 - 0.04));
      if (s < 0) end.rotation.y = Math.PI;
      roofG.add(end);
    });
    wallMats.push(roofMat);

    // 용마루 장식
    box(roofG, rw * 0.98, 0.1, 0.16, null, 0, 0.24 + H + roofH, 0, { material: mat(roofCol.clone().multiplyScalar(0.8), { rough: 0.7 }) });

    // 2층 (5단계부터)
    var topY = 0.24 + H;
    if (tier >= 5) {
      var fh = 1.7;
      rbox(g, w - 0.15, fh, d - 0.15, 0.08, null, spec.cx, topY + fh / 2, spec.cz,
        { material: mat(wall.clone().lerp(new T.Color(0xffffff), 0.10), { rough: 0.88 }) });
      roofG.position.y = fh;
      topY += fh;
      for (var wf = -1; wf <= 1; wf++) {
        var uw = box(g, 0.8, 0.7, 0.06, null, spec.cx + Math.cos(a) * wf * 1.9, topY - 0.85,
          spec.cz - Math.sin(a) * wf * 1.9 + 0, { material: mat(0xffe2a8, { rough: 0.4 }) });
        uw.rotation.y = a;
      }
    } else {
      roofG.position.y = 0;
    }

    // 6단계 테라스 · 7단계 울타리 · 8단계 날개 · 9단계 기둥 · 10단계 유리 탑
    var fx = -Math.sin(a), fz = -Math.cos(a);
    var rx = Math.cos(a), rz = -Math.sin(a);
    var doorX = spec.doorMid[0], doorZ = spec.doorMid[1];
    if (tier >= 6) {
      var tg = new T.Group();
      tg.position.set(doorX + fx * 1.1, 0, doorZ + fz * 1.1);
      tg.rotation.y = a;
      g.add(tg);
      rbox(tg, 3.2, 0.1, 1.6, 0.03, 0xc9a77a, 0, 0.28, 0, { rough: 0.9 });
      for (var tr = -1; tr <= 1; tr++) {
        box(tg, 0.05, 0.26, 0.05, 0xfff8ec, tr * 1.3, 0.46, 0.72, { rough: 0.9 });
      }
      box(tg, 2.8, 0.05, 0.05, 0xfff8ec, 0, 0.58, 0.72, { rough: 0.9 });
      cyl(tg, 0.04, 0.04, 1.5, 0x8a7358, -1.2, 1.0, -0.1, { seg: 6 });
      var um = new T.Mesh(new T.ConeGeometry(0.8, 0.3, 8), mat(owner.clone().multiplyScalar(0.85), { rough: 0.7 }));
      um.position.set(-1.2, 1.75, -0.1);
      tg.add(um);
    }
    if (tier >= 7) {
      var fenceMat = mat(0xf8efdb, { rough: 0.9 });
      for (var fk = -6; fk <= 6; fk++) {
        box(g, 0.06, 0.42, 0.06, null, doorX + fx * 3.4 + rx * fk * 0.62, 0.45, doorZ + fz * 3.4 + rz * fk * 0.62, { material: fenceMat });
      }
      box(g, w + 0.6, 0.05, 0.05, null, doorX + fx * 3.4, 0.62, doorZ + fz * 3.4, { material: fenceMat }).rotation.y = a;
    }
    if (tier >= 8) {
      [-1, 1].forEach(function (s) {
        rbox(g, 1.6, H * 0.95, d - 0.6, 0.06, null, spec.cx + rx * s * (spec.halfW + 0.85), 0.24 + H * 0.48,
          spec.cz + rz * s * (spec.halfW + 0.85), { material: mat(wall.clone().multiplyScalar(0.97), { rough: 0.88 }) });
      });
    }
    if (tier >= 9) {
      for (var ck = -2; ck <= 2; ck++) {
        cyl(g, 0.09, 0.1, 1.1, 0xfdf6e6, doorX + fx * 1.9 + rx * ck * 0.8, 0.75, doorZ + fz * 1.9 + rz * ck * 0.8, { seg: 10 });
      }
      box(g, w + 0.3, 0.08, d + 0.3, null, spec.cx, 0.24 + H + 0.04, spec.cz, { material: mat(0xffe9a8, { metal: 0.6, rough: 0.34 }) });
    }
    if (tier >= 10) {
      var tower = new T.Group();
      tower.position.set(spec.cx - fx * 1.4, topY, spec.cz - fz * 1.4);
      g.add(tower);
      rbox(tower, 2.6, 2.4, 2.6, 0.08, null, 0, 2.4, 0,
        { material: mat(new T.Color(0xbcd9ee), { rough: 0.16, metal: 0.6, transparent: true, opacity: 0.9 }) });
      for (var tb = 0; tb < 4; tb++) {
        box(tower, 2.7, 0.08, 2.7, null, 0, 0.6 + tb * 0.62, 0, { material: new T.MeshBasicMaterial({ color: 0x8fe0ff }) });
      }
      var beacon = new T.Mesh(sphereGeo(0.1), new T.MeshBasicMaterial({ color: 0xff7a7a }));
      beacon.position.set(0, 4.9, 0);
      tower.add(beacon);
      g.userData.beacon = beacon;
    }

    // 가구 — 평면도 그대로
    (spec.solids || []).forEach(function (f) { furniturePiece(g, f); });

    // 현관 램프 + 불빛
    var lampMat = new T.MeshStandardMaterial({
      color: 0xfff4d5, emissive: colorHex, emissiveIntensity: 0.7, roughness: 0.35
    });
    var lamp = new T.Mesh(sphereGeo(0.085), lampMat);
    lamp.position.set(doorX + fx * 0.35 + rx * (spec.door / 2 + 0.3), 0.24 + 2.5, doorZ + fz * 0.35 + rz * (spec.door / 2 + 0.3));
    g.add(lamp);
    var halo = new T.Mesh(sphereGeo(0.3), new T.MeshBasicMaterial({
      color: colorHex, transparent: true, opacity: 0, depthWrite: false, blending: T.AdditiveBlending
    }));
    halo.position.copy(lamp.position);
    g.add(halo);
    var doorGlow = new T.Mesh(new T.PlaneGeometry(spec.door * 0.8, 1.9),
      new T.MeshBasicMaterial({ color: 0xffe6b4, transparent: true, opacity: 0.3, side: T.DoubleSide }));
    doorGlow.position.set(doorX + fx * 0.02, 0.24 + 1.1, doorZ + fz * 0.02);
    doorGlow.rotation.y = a + Math.PI;
    g.add(doorGlow);

    // 손가락 판정 — 건물 전체
    var hit = new T.Mesh(boxGeo(w, H + 1, d), new T.MeshBasicMaterial({ visible: false }));
    hit.position.set(spec.cx, 0.24 + (H + 1) / 2, spec.cz);
    hit.userData.houseOwner = i;
    g.add(hit);

    dropShadow(g, w + 4.0, 0.02);
    return { group: g, lampMat: lampMat, halo: halo, doorGlow: doorGlow, roof: roofG, wallMats: wallMats, spec: spec };
  }

  /** 집 한 채 — 단계가 바뀌면 그 자리에서 다시 짓는다. */
  function makeHouse(i, colorHex) {
    var slot = { color: colorHex, tier: 0, group: null, lampMat: null, halo: null, doorGlow: null };
    slot.setTier = function (tier) {
      tier = Math.max(1, Math.min(10, tier | 0));
      if (tier === slot.tier) return;
      if (slot.group) {
        houseGroup.remove(slot.group);
        disposeTree(slot.group);
      }
      var built = buildHouse(i, colorHex, tier);
      slot.group = built.group;
      slot.lampMat = built.lampMat;
      slot.halo = built.halo;
      slot.doorGlow = built.doorGlow;
      slot.wallMats = built.wallMats;
      slot.spec = built.spec;
      slot.tier = tier;
    };
    slot.setTier(1);
    return slot;
  }

  for (var hi = 0; hi < 10; hi++) houses.push(makeHouse(hi, PET_COLORS[hi]));

  // ---------------------------------------------------------------- 글자 텍스처 (머리 위 이름·말풍선·간판)
  /** 캔버스 글자 → Three 텍스처. 한국어는 기기 기본 폰트로 그린다. */
  function textTexture(text, o) {
    o = o || {};
    var w = o.w || 512;
    var h = o.h || 128;
    var c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    var g = c.getContext('2d');
    if (o.bg) {
      g.fillStyle = o.bg;
      var r = o.radius === undefined ? 26 : o.radius;
      g.beginPath();
      g.moveTo(r, 4);
      g.lineTo(w - r, 4);
      g.quadraticCurveTo(w - 4, 4, w - 4, r);
      g.lineTo(w - 4, h - r);
      g.quadraticCurveTo(w - 4, h - 4, w - r, h - 4);
      g.lineTo(r, h - 4);
      g.quadraticCurveTo(4, h - 4, 4, h - r);
      g.lineTo(4, r);
      g.quadraticCurveTo(4, 4, r, 4);
      g.fill();
    }
    g.font = (o.weight || 'bold') + ' ' + (o.size || 44) + 'px "Noto Sans KR", Roboto, sans-serif';
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillStyle = o.color || '#3a2e3c';
    g.fillText(text, w / 2, h / 2 + 2);
    var tex = new T.CanvasTexture(c);
    tex.minFilter = T.LinearFilter;
    return tex;
  }

  // ---------------------------------------------------------------- 마을 순환 트랙 (1:1 내기 · 심판)
  // 마을 전체를 한 바퀴 두르는 고리 트랙. 반지름·차선·결승선은 러스트(layout.rs)가 정한다.
  var trackGroup = new T.Group();
  scene.add(trackGroup);

  /** 링 지오메트리를 땅에 눕힌다(링 각도 = 방위 - 90°). */
  function flatRing(r0, r1, color, y, o) {
    o = o || {};
    var m = new T.Mesh(new T.RingGeometry(r0, r1, o.seg || 256, 1,
      o.start !== undefined ? o.start - Math.PI / 2 : 0, o.len !== undefined ? o.len : Math.PI * 2),
      o.material || mat(color, { rough: o.rough || 0.92 }));
    m.rotation.x = -Math.PI / 2;
    m.position.y = y;
    m.receiveShadow = true;
    return m;
  }

  var checkerTex = (function () {
    var c = document.createElement('canvas');
    c.width = 64;
    c.height = 16;
    var g2 = c.getContext('2d');
    for (var y = 0; y < 2; y++) {
      for (var x = 0; x < 8; x++) {
        g2.fillStyle = ((x + y) % 2) ? '#2e2634' : '#fff8ec';
        g2.fillRect(x * 8, y * 8, 8, 8);
      }
    }
    return new T.CanvasTexture(c);
  })();

  /** 타원 고리를 땅에 눕힌다(트랙 중심 기준). */
  function ovalRing(ax, az, width, color, y, o) {
    o = o || {};
    var m = new T.Mesh(new T.ShapeGeometry(ellipseRingShape(ax, az, width), 160),
      o.material || mat(color, { rough: o.rough || 0.92 }));
    m.rotation.x = -Math.PI / 2;
    m.position.set(TR.cx, y, TR.cz);
    m.receiveShadow = true;
    trackGroup.add(m);
    return m;
  }

  /** 트랙 둘레 한 점(매개변수 φ, 가운데 선에서 off 만큼 바깥). */
  function ovalPoint(phi, off) {
    return [TR.cx + Math.cos(phi) * (TR.ax + off), TR.cz + Math.sin(phi) * (TR.az + off)];
  }

  (function buildTrack() {
    var line = new T.MeshBasicMaterial({ color: 0xfff6e2 });
    // 연석 · 주로 · 결 · 차선
    ovalRing(TR.ax + TRACK_W + 0.22, TR.az + TRACK_W + 0.22, TRACK_W * 2 + 0.44, 0xf3e6cf, 0.02);
    ovalRing(TR.ax + TRACK_W, TR.az + TRACK_W, TRACK_W * 2, 0xd98f6a, 0.03);
    ovalRing(TR.ax + 0.18, TR.az + 0.18, 0.36, 0xe3a07a, 0.031);
    [1, -1].forEach(function (side) {
      var o = LANE_OFFSET * side;
      ovalRing(TR.ax + o + 0.03, TR.az + o + 0.03, 0.06, null, 0.034, { material: line });
    });
    [-1, 1].forEach(function (side) {
      var o = side * (TRACK_W - 0.06);
      ovalRing(TR.ax + o + 0.03, TR.az + o + 0.03, 0.06, null, 0.034, { material: line });
    });
    // 안쪽 잔디
    var infield = new T.Mesh(new T.CircleGeometry(1, 64), mat(0x8cc96e, { rough: 0.95 }));
    infield.scale.set(TR.ax - TRACK_W - 0.05, TR.az - TRACK_W - 0.05, 1);
    infield.rotation.x = -Math.PI / 2;
    infield.position.set(TR.cx, 0.036, TR.cz);
    trackGroup.add(infield);

    // 결승선 — 동쪽(마을 쪽), 트랙을 가로지르는 체크무늬
    var fin = TR.finish;
    var finish = new T.Mesh(new T.PlaneGeometry(TRACK_W * 2, 0.55), new T.MeshBasicMaterial({ map: checkerTex }));
    finish.rotation.x = -Math.PI / 2;
    finish.position.set(fin[0], 0.04, fin[1]);
    trackGroup.add(finish);

    // 결승 아치
    var arch = new T.Group();
    arch.position.set(fin[0], 0, fin[1]);
    trackGroup.add(arch);
    [-1, 1].forEach(function (sx) {
      cyl(arch, 0.07, 0.08, 2.6, 0xfff8ec, sx * (TRACK_W + 0.3), 1.3, 0, { seg: 10 });
    });
    box(arch, TRACK_W * 2 + 0.75, 0.12, 0.1, 0x6b5a49, 0, 2.58, 0, {});
    var banner = new T.Mesh(new T.PlaneGeometry(TRACK_W * 2 + 0.4, 0.52),
      new T.MeshBasicMaterial({ map: textTexture('🏁 결승', { w: 640, h: 128, size: 72, bg: 'rgba(255,248,236,0.96)', color: '#5a2a2a' }), transparent: true, side: T.DoubleSide }));
    banner.position.set(0, 2.25, 0);
    arch.add(banner);

    // 거리 표지 — 25% · 50% · 75%
    (TR.marks || []).forEach(function (p, k) {
      var g = new T.Group();
      g.position.set(p[0], 0, p[1]);
      g.rotation.y = Math.atan2(p[0] - TR.cx, p[1] - TR.cz) + Math.PI;
      trackGroup.add(g);
      cyl(g, 0.035, 0.04, 0.8, 0x8a7358, 0, 0.4, 0, { seg: 6 });
      var tag = new T.Mesh(new T.PlaneGeometry(0.7, 0.3), new T.MeshBasicMaterial({
        map: textTexture(((k + 1) * 25) + '%', { w: 256, h: 112, size: 64, bg: 'rgba(255,248,236,0.95)', color: '#7a3b3b' }),
        transparent: true, side: T.DoubleSide
      }));
      tag.position.y = 0.92;
      g.add(tag);
    });

    // 심판대
    var post = { x: TR.referee[0], z: TR.referee[1] };
    cyl(trackGroup, 0.62, 0.7, 0.12, 0xf2e8d5, post.x, 0.06, post.z, { seg: 24 });
    cyl(trackGroup, 0.05, 0.06, 1.7, 0x6b5a49, post.x + 0.42, 0.85, post.z + 0.2, { seg: 8 });
    var flag = new T.Mesh(new T.PlaneGeometry(0.46, 0.3), new T.MeshBasicMaterial({ map: checkerTex, side: T.DoubleSide }));
    flag.position.set(post.x + 0.62, 1.66, post.z + 0.2);
    trackGroup.add(flag);

    // 관중석 — 결승선 양옆(마을 쪽)
    [-1, 1].forEach(function (side) {
      var g = new T.Group();
      g.position.set(fin[0] + TRACK_W + 2.0, 0, fin[1] + side * 5.0);
      g.rotation.y = -Math.PI / 2; // 트랙(서쪽)을 본다
      trackGroup.add(g);
      for (var row = 0; row < 3; row++) {
        rbox(g, 3.0, 0.16, 0.5, 0.04, [0xff9d8a, 0xffd166, 0x8fd6b4][row], 0, 0.1 + row * 0.22, -row * 0.45, { rough: 0.7 });
      }
      dropShadow(g, 3.6, 0.03);
    });

    // 트랙 안 전광판
    var board = new T.Mesh(new T.PlaneGeometry(4.2, 0.9), new T.MeshBasicMaterial({
      map: textTexture('🏁 트랙 · 한 바퀴 ' + Math.round(TR.lap) + 'm', { w: 900, h: 190, size: 76, bg: 'rgba(46,38,52,0.92)', color: '#ffe296' }),
      transparent: true, side: T.DoubleSide
    }));
    board.position.set(TR.cx + 3.2, 2.1, TR.cz);
    board.rotation.y = Math.PI / 2;
    trackGroup.add(board);
    [-1.9, 1.9].forEach(function (dz) {
      cyl(trackGroup, 0.06, 0.07, 1.7, 0x6b5a49, TR.cx + 3.2, 0.85, TR.cz + dz, { seg: 8 });
    });
  })();

  // ---------------------------------------------------------------- 상가 거리 (가게 5칸 · 상인)
  // 장비점 · 건축사무소 · 가구점 · 마트 · 카페가 호를 따라 붙어 있다. 무엇을 파는지·매출은 러스트가 준다.
  var shopGroup = new T.Group();
  scene.add(shopGroup);
  var shopRigs = [];

  function hexOf(rgb) { return (rgb[0] << 16) | (rgb[1] << 8) | rgb[2]; }

  function awningTexture(rgb) {
    var c = document.createElement('canvas');
    c.width = 128;
    c.height = 32;
    var g2 = c.getContext('2d');
    for (var i = 0; i < 8; i++) {
      g2.fillStyle = i % 2 ? '#fff6e4' : css(rgb);
      g2.fillRect(i * 16, 0, 16, 32);
    }
    return new T.CanvasTexture(c);
  }

  /** 진열창 속 상품 — 가게 종류마다 다르다. */
  function shopWares(g, kind, z) {
    var y = 1.08;
    if (kind === 'gear') {
      box(g, 0.32, 0.14, 0.16, 0xff8f6a, -0.5, y, z, { rough: 0.6 });
      box(g, 0.24, 0.1, 0.12, 0x8fd0ff, 0.0, y, z, { rough: 0.5, metal: 0.4 });
      cyl(g, 0.08, 0.12, 0.28, 0xffd166, 0.5, y + 0.06, z, { rz: Math.PI / 2, metal: 0.4 });
    } else if (kind === 'build') {
      [-0.5, 0.05, 0.55].forEach(function (x, k) {
        box(g, 0.24, 0.18, 0.2, [0xfff0dc, 0xf7d9b8, 0xe9f0ff][k], x, y, z, {});
        var r = new T.Mesh(new T.ConeGeometry(0.2, 0.16, 4), mat([0xe08a72, 0x7fb8f0, 0x86d3b0][k]));
        r.rotation.y = Math.PI / 4;
        r.position.set(x, y + 0.17, z);
        g.add(r);
      });
    } else if (kind === 'furniture') {
      rbox(g, 0.5, 0.14, 0.2, 0.04, 0xc7a9ef, -0.42, y - 0.02, z, {});
      rbox(g, 0.5, 0.18, 0.06, 0.03, 0xb89bdc, -0.42, y + 0.1, z - 0.08, {});
      box(g, 0.24, 0.3, 0.14, 0xb98a5a, 0.35, y + 0.06, z, {});
      sph(g, 0.08, 0x74bd5c, 0.62, y + 0.02, z, {});
    } else if (kind === 'food') {
      [[-0.5, 0xff6b5a], [-0.25, 0xffd166], [0.0, 0x9be36b], [0.25, 0xffa94d], [0.5, 0xc45ad8]].forEach(function (f) {
        sph(g, 0.09, f[1], f[0], y, z, { rough: 0.5 });
      });
      box(g, 1.3, 0.06, 0.26, 0xc8a173, 0, y - 0.1, z, {});
    } else if (kind === 'charge') {
      [-0.45, 0.0, 0.45].forEach(function (x, k) {
        rbox(g, 0.2, 0.32, 0.12, 0.03, 0x3a4a6a, x, y + 0.04, z, {});
        box(g, 0.14, 0.22 * (k + 1) / 3, 0.02, 0x7ee08a, x, y - 0.06 + 0.11 * (k + 1) / 3, z + 0.07, {});
      });
    } else {
      [-0.45, 0.0, 0.45].forEach(function (x, k) {
        cyl(g, 0.08, 0.06, 0.16, [0xfff8ec, 0xffd6e0, 0xd6f0ff][k], x, y, z, { seg: 12 });
        cyl(g, 0.085, 0.085, 0.02, 0x8a5a3a, x, y + 0.08, z, { seg: 12 });
      });
    }
  }

  function buildShop(sp) {
    var g = new T.Group();
    g.position.set(sp.pos[0], 0, sp.pos[1]);
    // 정면(+z)이 facing 반대쪽(마을 쪽)을 본다 — Rect 규약과 같다.
    g.rotation.y = Math.atan2(-Math.sin(sp.facing), -Math.cos(sp.facing));
    shopGroup.add(g);
    var w = sp.halfW * 2 - 0.04;
    var d = sp.halfD * 2;
    var base = new T.Color(hexOf(sp.color));
    var wallCol = base.clone().lerp(new T.Color(0xfff8ec), 0.72);
    var wood = 0xb98a5a;

    rbox(g, w + 0.05, 0.14, d + 0.3, 0.04, 0xe9d8b8, 0, 0.07, 0.12, { rough: 0.9 });
    rbox(g, w, 1.9, d, 0.06, null, 0, 1.09, 0, { material: mat(wallCol, { rough: 0.9 }) });
    [-1, 1].forEach(function (sx) {
      box(g, 0.12, 1.9, 0.12, null, sx * (w / 2 - 0.06), 1.09, d / 2 - 0.06, { material: mat(wood, { rough: 0.75 }) });
    });
    // 지붕 — 가게 색 판 + 처마
    box(g, w + 0.12, 0.14, d + 0.3, null, 0, 2.11, 0.08, { material: mat(base.clone().multiplyScalar(0.9), { rough: 0.7 }) });
    box(g, w - 0.4, 0.36, 0.12, null, 0, 2.34, d / 2 - 0.1, { material: mat(wallCol, { rough: 0.85 }) });
    // 차양
    var awning = new T.Mesh(new T.PlaneGeometry(w - 0.2, 0.8),
      new T.MeshStandardMaterial({ map: awningTexture(sp.color), side: T.DoubleSide, roughness: 0.85 }));
    awning.rotation.x = -0.6;
    awning.position.set(0, 1.82, d / 2 + 0.32);
    g.add(awning);
    // 간판 — 가게 이름
    var board = new T.Mesh(new T.PlaneGeometry(w - 0.3, 0.42), new T.MeshBasicMaterial({
      map: textTexture(sp.name, { w: 640, h: 128, size: 66, bg: 'rgba(255,248,236,0.96)', color: css(sp.color.map(function (v) { return Math.round(v * 0.55); })) }),
      transparent: true
    }));
    board.position.set(0, 2.36, d / 2 - 0.03);
    g.add(board);
    // 진열창 + 상품
    rbox(g, w - 0.5, 0.78, 0.07, 0.03, null, 0, 1.18, d / 2 + 0.01, { material: mat(0x2a2732, { rough: 0.3, metal: 0.4 }) });
    var glow = new T.Mesh(new T.PlaneGeometry(w - 0.62, 0.66), new T.MeshBasicMaterial({ color: 0xffe3ab }));
    glow.position.set(0, 1.18, d / 2 + 0.05);
    g.add(glow);
    shopWares(g, sp.kind, d / 2 + 0.1);
    // 문 · 계산대
    rbox(g, 0.5, 0.62, 0.06, 0.04, null, w / 2 - 0.42, 0.45, d / 2 + 0.02, { material: mat(base.clone().multiplyScalar(0.7), { rough: 0.55 }) });
    rbox(g, 1.1, 0.5, 0.36, 0.04, null, -0.5, 0.39, d / 2 + 0.55, { material: mat(wood, { rough: 0.8 }) });
    box(g, 1.14, 0.05, 0.4, null, -0.5, 0.66, d / 2 + 0.55, { material: mat(0xfff3dc, { rough: 0.7 }) });
    // 충전소는 앞에 충전 패드 3개
    if (sp.kind === 'charge') {
      [-0.95, 0, 0.95].forEach(function (x) {
        cyl(g, 0.36, 0.4, 0.06, 0x3a4a6a, x, 0.03, d / 2 + 1.0, { seg: 20 });
        var ring = new T.Mesh(new T.TorusGeometry(0.3, 0.025, 6, 24), new T.MeshBasicMaterial({ color: 0x8fe0ff }));
        ring.rotation.x = Math.PI / 2;
        ring.position.set(x, 0.07, d / 2 + 1.0);
        g.add(ring);
        box(g, 0.14, 0.9, 0.14, 0xe8eef8, x, 0.45, d / 2 + 0.55, {});
        sph(g, 0.06, 0x7ee08a, x, 0.92, d / 2 + 0.6, {});
      });
    }
    // 카페는 바깥 테이블·파라솔
    if (sp.kind === 'cafe') {
      [[-0.9, d / 2 + 1.5], [0.8, d / 2 + 1.65]].forEach(function (t) {
        cyl(g, 0.3, 0.3, 0.04, 0xfff8ec, t[0], 0.52, t[1], { seg: 16 });
        cyl(g, 0.03, 0.03, 0.5, 0x8a7358, t[0], 0.26, t[1], { seg: 6 });
        cyl(g, 0.02, 0.02, 1.5, 0x8a7358, t[0], 0.9, t[1], { seg: 6 });
        var um = new T.Mesh(new T.ConeGeometry(0.6, 0.26, 8), mat(hexOf(sp.color), { rough: 0.6 }));
        um.position.set(t[0], 1.66, t[1]);
        um.castShadow = true;
        g.add(um);
      });
    }
    // 머리 위 매출 판 + 열림/닫힘 팻말
    var stat = new T.Mesh(new T.PlaneGeometry(1.9, 0.36), new T.MeshBasicMaterial({ transparent: true, depthWrite: false }));
    stat.position.set(0, 2.92, 0.2);
    g.add(stat);
    var openSign = new T.Mesh(new T.PlaneGeometry(0.62, 0.26), new T.MeshBasicMaterial({ transparent: true }));
    openSign.position.set(w / 2 - 0.42, 0.98, d / 2 + 0.07);
    g.add(openSign);
    dropShadow(g, w + 1.6, 0.028);
    return { spec: sp, group: g, stat: stat, openSign: openSign, glow: glow, key: '', open: null, flash: 0 };
  }

  L.shops.forEach(function (sp) { shopRigs.push(buildShop(sp)); });

  /** 가게 머리 위 판 — "매출 1,234만 · 12건" */
  function updateShopSigns(shops) {
    (shops || []).forEach(function (st, k) {
      var rig = shopRigs[k];
      if (!rig) return;
      var key = st.revenue + '/' + st.sales;
      if (key !== rig.key) {
        if (rig.key && st.sales > 0) rig.flash = 1.4; // 방금 팔렸다
        rig.key = key;
        if (rig.stat.material.map) rig.stat.material.map.dispose();
        rig.stat.material.map = textTexture('매출 ' + moneyText(st.revenue) + ' · ' + st.sales + '건',
          { w: 640, h: 120, size: 54, bg: 'rgba(255,252,244,0.92)', color: '#1d5c3a' });
        rig.stat.material.needsUpdate = true;
      }
      if (st.open !== rig.open) {
        rig.open = st.open;
        if (rig.openSign.material.map) rig.openSign.material.map.dispose();
        rig.openSign.material.map = textTexture(st.open ? 'OPEN' : 'CLOSED',
          { w: 256, h: 104, size: 52, bg: st.open ? 'rgba(255,226,150,0.95)' : 'rgba(90,82,102,0.92)', color: st.open ? '#7a4b00' : '#f4eefa' });
        rig.openSign.material.needsUpdate = true;
        rig.glow.material.color.setHex(st.open ? 0xffe3ab : 0x6e6478);
      }
    });
  }

  function updateShopFx(dt, cam) {
    shopRigs.forEach(function (rig) {
      rig.stat.quaternion.copy(cam.quaternion);
      // 부모 회전을 무시하고 카메라를 보게
      var pq = rig.group.quaternion.clone().invert();
      rig.stat.quaternion.premultiply(pq);
      if (rig.flash > 0) {
        rig.flash = Math.max(0, rig.flash - dt);
        var k = 1 + 0.18 * Math.sin(rig.flash * 14) * (rig.flash / 1.4);
        rig.stat.scale.set(k, k, 1);
      } else {
        rig.stat.scale.set(1, 1, 1);
      }
    });
  }

  // ---------------------------------------------------------------- 협동조합 공장 · 마을 은행 · 신규 주거 단지
  // 좌표·외벽·작업 자리·창구는 모두 러스트(layout.rs)가 정한다. 여기서는 그린다.
  var FC = L.factory;
  var BK = L.bank;
  var DS = L.district;
  var factoryRig = null;
  var bankRig = null;
  var districtHomes = [];
  var factoryProps = null;

  /** 러스트가 준 외벽 [cx,cz,angle,halfW,halfD] 를 그대로 세운다(문은 비어 있다). */
  function buildShell(parent, walls, h, color, o) {
    (walls || []).forEach(function (w) {
      var m = rbox(parent, w[3] * 2, h, w[4] * 2, 0.02, color, w[0], h / 2 + 0.06, w[1],
        { rough: 0.78, metal: (o && o.metal) || 0.15 });
      m.rotation.y = w[2];
    });
  }

  /** 공장(14×10) — 정문 3.2m·큰 창 4·U자 순환 통로(2.8m)·기계 A/B·창고·포장대. */
  function buildFactory(spec, b) {
    var g = new T.Group();
    scene.add(g);
    var h = spec.height;
    var steel = 0x8195b8;
    box(g, spec.halfW * 2 + 0.8, 0.2, spec.halfD * 2 + 0.8, 0xbfc6cf, spec.cx, 0.1, spec.cz, { rough: 0.95 });
    box(g, spec.halfW * 2 - 0.2, 0.05, spec.halfD * 2 - 0.2, 0xc9d2da, spec.cx, 0.21, spec.cz, { rough: 0.9 });
    var wallMats = buildSpecWalls(g, b, steel, {});
    // 지붕 + 채광창 + 톱니
    var roofMat = mat(0x7f93b4, { rough: 0.6, metal: 0.3, side: T.DoubleSide });
    var roof = box(g, spec.halfW * 2 + 1.4, 0.3, spec.halfD * 2 + 1.4, null, spec.cx, h + 0.35, spec.cz, { material: roofMat });
    for (var sk = 0; sk < 3; sk++) {
      var pane = new T.Mesh(new T.PlaneGeometry(spec.halfW * 1.7, 0.8),
        new T.MeshBasicMaterial({ color: 0xe9f6ff, transparent: true, opacity: 0.85, side: T.DoubleSide }));
      pane.rotation.x = -Math.PI / 2;
      pane.position.set(spec.cx, h + 0.52, spec.cz - 3.0 + sk * 3.0);
      g.add(pane);
    }
    for (var sw = 0; sw < 3; sw++) {
      var tooth = new T.Mesh(new T.BoxGeometry(spec.halfW * 1.8, 0.6, 1.2), mat(0xb9cbe6, { rough: 0.55, metal: 0.25 }));
      tooth.position.set(spec.cx, h + 0.8, spec.cz - 3.2 + sw * 3.2);
      tooth.rotation.x = -0.32;
      tooth.castShadow = true;
      g.add(tooth);
    }
    // 굴뚝 + 연기
    var chimX = spec.cx + spec.halfW - 1.6, chimZ = spec.cz - spec.halfD + 1.6;
    cyl(g, 0.55, 0.65, 2.6, 0x8a97a8, chimX, h + 1.4, chimZ, { seg: 14, metal: 0.4 });
    for (var sm = 0; sm < 3; sm++) {
      var puff = new T.Mesh(sphereGeo(0.5 + sm * 0.16), new T.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.36 - sm * 0.09 }));
      puff.position.set(chimX + sm * 0.4, h + 3.0 + sm * 0.7, chimZ);
      g.add(puff);
    }
    // 간판 (정면 = 남쪽)
    var sign = new T.Mesh(new T.PlaneGeometry(7.0, 1.3), new T.MeshBasicMaterial({
      map: textTexture('협동조합 공장', { w: 768, h: 160, size: 96, bg: 'rgba(30,52,88,0.96)', color: '#ffe9a8' }),
      transparent: true, side: T.DoubleSide
    }));
    sign.position.set(spec.cx, h + 1.6, spec.cz + spec.halfD + 0.12);
    g.add(sign);
    // 설비는 평면도 그대로
    (b.solids || []).forEach(function (f) { furniturePiece(g, f); });
    // 천장 마감 + 작업등
    var ceil1 = new T.Mesh(new T.PlaneGeometry(spec.halfW * 2 - 0.3, spec.halfD * 2 - 0.3),
      new T.MeshBasicMaterial({ color: 0xdfe8f4, side: T.DoubleSide }));
    ceil1.rotation.x = Math.PI / 2;
    ceil1.position.set(spec.cx, h - 0.05, spec.cz);
    g.add(ceil1);
    [-3.2, 0, 3.2].forEach(function (off) {
      var work = new T.PointLight(0xfff0cc, 0.34, 13);
      work.position.set(spec.cx + off, h - 0.6, spec.cz);
      g.add(work);
    });
    // 작업 자리 표시
    (spec.spots || []).forEach(function (sp) {
      var ring = new T.Mesh(new T.RingGeometry(0.3, 0.4, 20),
        new T.MeshBasicMaterial({ color: 0xffd166, transparent: true, opacity: 0.7, side: T.DoubleSide }));
      ring.rotation.x = -Math.PI / 2;
      ring.position.set(sp.pos[0], 0.26, sp.pos[1]);
      g.add(ring);
    });
    var hit = new T.Mesh(boxGeo(spec.halfW * 2, h, spec.halfD * 2), new T.MeshBasicMaterial({ visible: false }));
    hit.position.set(spec.cx, h / 2, spec.cz);
    hit.userData.building = 'factory';
    g.add(hit);
    return { group: g, crates: [], wallMats: wallMats, roofMat: roofMat };
  }

  /** 마을 은행(11×9) — 정문 3.0m·큰 유리창·로비·창구 3칸·금고실. */
  function buildBank(spec, b) {
    var g = new T.Group();
    scene.add(g);
    var h = spec.height;
    var stone = 0xd8e4d2;
    box(g, spec.halfW * 2 + 0.8, 0.2, spec.halfD * 2 + 0.8, 0xe7e0c8, spec.cx, 0.1, spec.cz, { rough: 0.9 });
    box(g, spec.halfW * 2 - 0.2, 0.05, spec.halfD * 2 - 0.2, 0xf1ece0, spec.cx, 0.21, spec.cz, { rough: 0.92 });
    var wallMats = buildSpecWalls(g, b, stone, {});
    var roofMat = mat(0x5f8f74, { rough: 0.7, side: T.DoubleSide });
    box(g, spec.halfW * 2 + 1.2, 0.26, spec.halfD * 2 + 1.2, null, spec.cx, h + 0.2, spec.cz, { material: roofMat });
    // 지붕 위 동전 표식
    cyl(g, 0.5, 0.5, 0.12, 0xffd166, spec.cx, h + 0.42, spec.cz, { metal: 0.75, rough: 0.3, seg: 20 });
    // 간판 두 개(앞·뒤)
    var sign = new T.Mesh(new T.PlaneGeometry(5.6, 0.95), new T.MeshBasicMaterial({
      map: textTexture('마을 은행', { w: 640, h: 120, size: 72, bg: 'rgba(40,80,58,0.94)', color: '#ffe9a8' }),
      transparent: true, side: T.DoubleSide
    }));
    sign.position.set(spec.cx, h + 0.75, spec.cz - spec.halfD - 0.14);
    g.add(sign);
    var sign2 = sign.clone();
    sign2.position.set(spec.cx, h * 0.7, spec.cz + spec.halfD + 0.1);
    g.add(sign2);
    // 설비(창구·금고실·의자·ATM·데스크)는 평면도 그대로
    (b.solids || []).forEach(function (f) { furniturePiece(g, f); });
    // 금고 원형 문 — 금고실 앞벽 가운데
    var vaultDoor = new T.Group();
    var vx = spec.cx, vz = spec.cz + 2.0;
    vaultDoor.position.set(vx, 1.35, vz);
    g.add(vaultDoor);
    cyl(vaultDoor, 1.0, 1.0, 0.22, 0x8a97a8, 0, 0, 0, { rx: Math.PI / 2, metal: 0.75, seg: 26 });
    cyl(vaultDoor, 0.22, 0.22, 0.1, 0xffe9a8, 0, 0, 0.14, { rx: Math.PI / 2, metal: 0.8, seg: 14 });
    for (var s2 = -1; s2 <= 1; s2 += 2) {
      box(vaultDoor, 0.1, 0.1, 0.1, 0xffd166, s2 * 0.62, 0, 0.12, { metal: 0.8 });
    }
    // 창구 번호
    for (var wn = 0; wn < 3; wn++) {
      var num = new T.Mesh(new T.PlaneGeometry(0.6, 0.36), new T.MeshBasicMaterial({
        map: textTexture((wn + 1) + '번 창구', { w: 256, h: 96, size: 46, bg: 'rgba(255,252,244,0.95)', color: '#2f5a44' }),
        transparent: true
      }));
      num.position.set(spec.cx - 2.2 + wn * 2.2, 2.5, spec.cz - 1.1);
      g.add(num);
    }
    var ceil2 = new T.Mesh(new T.PlaneGeometry(spec.halfW * 2 - 0.3, spec.halfD * 2 - 0.3),
      new T.MeshBasicMaterial({ color: 0xe8eef8, side: T.DoubleSide }));
    ceil2.rotation.x = Math.PI / 2;
    ceil2.position.set(spec.cx, h - 0.05, spec.cz);
    g.add(ceil2);
    var lamp2 = new T.PointLight(0xffe9c8, 0.42, 12);
    lamp2.position.set(spec.cx, h - 0.7, spec.cz);
    g.add(lamp2);
    var hit = new T.Mesh(boxGeo(spec.halfW * 2, h, spec.halfD * 2), new T.MeshBasicMaterial({ visible: false }));
    hit.position.set(spec.cx, h / 2, spec.cz);
    hit.userData.building = 'bank';
    g.add(hit);
    return { group: g, wallMats: wallMats, roofMat: roofMat };
  }

  if (FC) factoryRig = buildFactory(FC, BLDS[FC.building || 0] || { walls: [], windows: [], solids: [] });
  if (BK) bankRig = buildBank(BK, BLDS[BK.building || 1] || { walls: [], windows: [], solids: [] });

  // 신규 주거 단지 — 심판·상인·은행장 + 새 이웃의 집 (4.6m × 4.0m, 문 2.0m, 실제 출입)
  (function buildDistrict() {
    if (!DS) return;
    DS.houses.forEach(function (hd, i) {
      var b = BLDS[hd.building];
      if (!b) return;
      var g = new T.Group();
      g.userData.districtOwner = i;
      scene.add(g);
      var c = new T.Color([0x6f86a8, 0xce9e5c, 0x74a08a, 0x96cee8, 0xf6bad2][i % 5]);
      var wall = c.clone().lerp(new T.Color(0xfff8ec), 0.6);
      rbox(g, b.halfW * 2 + 0.8, 0.18, b.halfD * 2 + 0.8, 0.05, 0xe9d8b8, b.cx, 0.09, b.cz, { rough: 0.9 });
      box(g, b.halfW * 2 - 0.15, 0.04, b.halfD * 2 - 0.15, 0xf4ebd8, b.cx, 0.2, b.cz, { rough: 0.95 });
      buildSpecWalls(g, b, wall, {});
      // 박공 지붕
      var roofG = new T.Group();
      roofG.position.set(b.cx, 0.24 + b.height, b.cz);
      roofG.rotation.y = b.angle;
      g.add(roofG);
      var rw = b.halfW * 2 + 0.7, rd = b.halfD * 2 + 0.7, rh = 0.95;
      var slant = Math.atan2(rh, rd / 2);
      var roofMat = mat(c.clone().multiplyScalar(0.86), { rough: 0.68, side: T.DoubleSide });
      [-1, 1].forEach(function (s) {
        var panel = new T.Mesh(new T.BoxGeometry(rw, 0.12, Math.hypot(rd / 2, rh)), roofMat);
        panel.position.set(0, rh / 2, s * rd / 4);
        panel.rotation.x = s * slant;
        panel.castShadow = true;
        roofG.add(panel);
      });
      var shp = new T.Shape();
      shp.moveTo(-rw / 2, 0); shp.lineTo(rw / 2, 0); shp.lineTo(0, rh); shp.lineTo(-rw / 2, 0);
      var gable = new T.ShapeGeometry(shp);
      [-1, 1].forEach(function (s) {
        var end2 = new T.Mesh(gable, mat(wall, { rough: 0.9, side: T.DoubleSide }));
        end2.position.set(0, 0, s * (rd / 2 - 0.03));
        if (s < 0) end2.rotation.y = Math.PI;
        roofG.add(end2);
      });
      (b.solids || []).forEach(function (f) { furniturePiece(g, f); });
      var plate = new T.Mesh(new T.PlaneGeometry(2.0, 0.4), new T.MeshBasicMaterial({
        map: textTexture(hd.name, { w: 512, h: 100, size: 58, bg: 'rgba(255,252,244,0.94)', color: '#4a3a2a' }),
        transparent: true, side: T.DoubleSide
      }));
      plate.position.set(b.cx, 2.0, b.doorMid[1] - 0.06);
      g.add(plate);
      var hit = new T.Mesh(boxGeo(b.halfW * 2, b.height + 0.6, b.halfD * 2), new T.MeshBasicMaterial({ visible: false }));
      hit.position.set(b.cx, (b.height + 0.6) / 2, b.cz);
      hit.userData.building = 'district';
      hit.userData.houseOwner = 10 + i;
      g.add(hit);
      districtHomes.push(g);
    });
    // 단지 가운데 작은 광장
    var plaza = new T.Mesh(new T.CircleGeometry(2.4, 28), mat(0xd8c6a4, { rough: 0.95 }));
    plaza.rotation.x = -Math.PI / 2;
    plaza.position.set(11.8, 0.021, DS.z - 5.0);
    scene.add(plaza);
    var tree = new T.Mesh(new T.IcosahedronGeometry(0.6, 0), mat(0x6fb85f, { flat: true }));
    tree.position.set(11.8, 0.85, DS.z - 5.0);
    tree.castShadow = true;
    scene.add(tree);
  })();

  function Robot(p) {
    this.id = p.id;
    this.group = new T.Group();
    this.body = new T.Group();
    this.head = new T.Group();
    this.arms = [];
    this.antennas = [];
    this.tips = [];
    this.wheels = [];
    this.cur = { x: p.x || 0, y: p.y || 0, z: p.z || 0 };
    this.target = { x: p.x || 0, y: p.y || 0, z: p.z || 0 };
    this.face = Math.PI / 2 - (p.face || 0);
    this.targetFace = this.face;
    this.stateId = -1;
    this.data = p;
    this.pulse = Math.random() * 6.28;
    this.lastX = this.cur.x;
    this.lastZ = this.cur.z;
    this.speed = 0;
    this.effects = [];
    this.nextEffect = 1 + Math.random() * 2;
    this.lens = [new LensCanvas(), new LensCanvas()];
    this.mouthCanvas = document.createElement('canvas');
    this.mouthCanvas.width = 192;
    this.mouthCanvas.height = 64;
    this.mouthCtx = this.mouthCanvas.getContext('2d');
    this.mouthTex = new T.CanvasTexture(this.mouthCanvas);
    this.build(p);
  }

  Robot.prototype.build = function (p) {
    var bodyColor = shade(p.color, 0.72);
    var accentColor = shade(p.accent, 0.88);
    this.bodyMat = new T.MeshStandardMaterial({
      color: bodyColor, metalness: 0.48, roughness: 0.48
    });
    this.darkMat = new T.MeshStandardMaterial({
      color: new T.Color(0x23232c), metalness: 0.72, roughness: 0.34
    });
    this.accentMat = new T.MeshStandardMaterial({
      color: accentColor, metalness: 0.3, roughness: 0.6
    });
    this.ledMat = new T.MeshBasicMaterial({ color: 0xffd27a });
    this.ledMat2 = new T.MeshBasicMaterial({ color: 0xfff0c0 });
    this.glassMat = new T.MeshStandardMaterial({
      color: new T.Color(0x0c0c12), metalness: 0.9, roughness: 0.12
    });

    // ---- 캐터필러 궤도 2개
    var self = this;
    [-1, 1].forEach(function (side) {
      var tread = new T.Mesh(boxGeo(0.22, 0.2, 0.52), self.darkMat);
      tread.position.set(side * 0.29, 0.12, 0);
      tread.castShadow = true;
      tread.receiveShadow = true;
      self.body.add(tread);
      // 무한궤도 이빨
      var beltMat = new T.MeshStandardMaterial({
        color: shade(p.accent, 0.55), metalness: 0.5, roughness: 0.6
      });
      var belt = new T.Mesh(boxGeo(0.235, 0.055, 0.46), beltMat);
      belt.position.set(side * 0.29, 0.185, 0);
      self.body.add(belt);
      for (var w = -1; w <= 1; w += 2) {
        var gear = new T.Mesh(cylGeo(0.075, 0.075, 0.06, 14), self.darkMat);
        gear.rotation.z = Math.PI / 2;
        gear.position.set(side * 0.4, 0.11, w * 0.16);
        self.body.add(gear);
        var hub = new T.Mesh(cylGeo(0.026, 0.026, 0.07, 10), self.ledMat);
        hub.rotation.z = Math.PI / 2;
        hub.position.set(side * 0.43, 0.11, w * 0.16);
        self.body.add(hub);
        self.wheels.push(gear);
      }
    });

    // ---- 섀시
    var chassis = new T.Mesh(roundedBoxGeo(0.64, 0.38, 0.42, 0.08), this.bodyMat);
    chassis.position.set(0, 0.46, 0);
    chassis.castShadow = true;
    chassis.receiveShadow = true;
    this.body.add(chassis);

    var bumper = new T.Mesh(roundedBoxGeo(0.62, 0.075, 0.4, 0.03), this.accentMat);
    bumper.position.set(0, 0.255, 0);
    this.body.add(bumper);

    var collar = new T.Mesh(roundedBoxGeo(0.5, 0.1, 0.34, 0.04), this.darkMat);
    collar.position.set(0, 0.71, 0);
    this.body.add(collar);

    var topPlate = new T.Mesh(roundedBoxGeo(0.5, 0.035, 0.32, 0.02), this.accentMat);
    topPlate.position.set(0, 0.665, 0);
    this.body.add(topPlate);

    var rivetMat = new T.MeshStandardMaterial({ color: new T.Color(0x6a5a52), metalness: 0.8, roughness: 0.35 });
    [[-0.27, 0.33], [0.27, 0.33], [-0.27, 0.61], [0.27, 0.61]].forEach(function (rv) {
      var r = new T.Mesh(sphereGeo(0.016), rivetMat);
      r.position.set(rv[0], rv[1], 0.212);
      self.body.add(r);
    });

    // ---- 가슴 LED 패널
    var panel = new T.Mesh(roundedBoxGeo(0.36, 0.32, 0.05, 0.03), this.glassMat);
    panel.position.set(0, 0.5, 0.21);
    this.body.add(panel);

    // 가슴 LED 창 — 9×7 점 화면. 프레임은 러스트(chest.rs)가 계산해 둔 것을 재생만 한다.
    this.chestCanvas = document.createElement('canvas');
    this.chestCanvas.width = 9 * 8;
    this.chestCanvas.height = 7 * 8;
    this.chestTex = new T.CanvasTexture(this.chestCanvas);
    this.chestTex.minFilter = T.LinearFilter;
    var chestScreen = new T.Mesh(new T.PlaneGeometry(0.3, 0.233),
      new T.MeshBasicMaterial({ map: this.chestTex, transparent: true }));
    chestScreen.position.set(0, 0.505, 0.238);
    this.body.add(chestScreen);
    this.chestFrame = -1;
    this.chestKey = '';

    // ---- 갑판 표시창(입) — 로봇은 말하지 않고 LED 로만 표정을 낸다
    var mouth = new T.Mesh(
      new T.PlaneGeometry(0.32, 0.11),
      new T.MeshBasicMaterial({ map: this.mouthTex, transparent: true, depthWrite: false })
    );
    mouth.position.set(0, 0.41, 0.243);
    this.body.add(mouth);

    // ---- 집게 팔 2개
    [-1, 1].forEach(function (side) {
      var shoulder = new T.Group();
      shoulder.position.set(side * 0.34, 0.6, 0);
      var joint = new T.Mesh(cylGeo(0.05, 0.05, 0.07, 12), self.darkMat);
      joint.rotation.z = Math.PI / 2;
      shoulder.add(joint);
      var upper = new T.Mesh(roundedBoxGeo(0.08, 0.2, 0.1, 0.03), self.bodyMat);
      upper.position.set(0, -0.11, 0);
      upper.castShadow = true;
      shoulder.add(upper);
      var elbow = new T.Mesh(sphereGeo(0.045), self.darkMat);
      elbow.position.set(0, -0.23, 0);
      shoulder.add(elbow);
      var fore = new T.Mesh(roundedBoxGeo(0.07, 0.18, 0.08, 0.025), self.bodyMat);
      fore.position.set(0, -0.33, 0);
      shoulder.add(fore);
      var claw = new T.Group();
      claw.position.set(0, -0.44, 0);
      [-1, 1].forEach(function (s2) {
        var finger = new T.Mesh(boxGeo(0.028, 0.09, 0.03), self.darkMat);
        finger.position.set(s2 * 0.035, -0.025, 0);
        finger.rotation.z = s2 * 0.35;
        claw.add(finger);
      });
      var wrist = new T.Mesh(sphereGeo(0.02), self.ledMat);
      claw.add(wrist);
      shoulder.add(claw);
      shoulder.userData.side = side;
      self.body.add(shoulder);
      self.arms.push(shoulder);
    });

    // ---- 목 + 쌍안경 카메라 헤드
    var neck = new T.Mesh(cylGeo(0.055, 0.065, 0.13, 12), this.darkMat);
    neck.position.set(0, 0.81, 0);
    this.body.add(neck);

    this.head.position.set(0, 0.93, 0);
    this.body.add(this.head);
    var housing = new T.Mesh(roundedBoxGeo(0.56, 0.28, 0.28, 0.06), this.bodyMat);
    housing.castShadow = true;
    this.head.add(housing);
    var brow = new T.Mesh(roundedBoxGeo(0.5, 0.05, 0.05, 0.02), this.accentMat);
    brow.position.set(0, 0.15, 0.1);
    this.head.add(brow);

    this.pupils = [];
    var selfHead = this;
    [-1, 1].forEach(function (side, idx) {
      var barrel = new T.Mesh(cylGeo(0.078, 0.088, 0.1, 16), selfHead.darkMat);
      barrel.rotation.x = Math.PI / 2;
      barrel.position.set(side * 0.115, 0.0, 0.14);
      selfHead.head.add(barrel);
      var bezel = new T.Mesh(new T.TorusGeometry(0.08, 0.013, 8, 20), selfHead.accentMat);
      bezel.position.set(side * 0.115, 0, 0.192);
      selfHead.head.add(bezel);
      var glass = new T.Mesh(new T.CircleGeometry(0.074, 20), selfHead.glassMat);
      glass.position.set(side * 0.115, 0, 0.188);
      selfHead.head.add(glass);
      var pupil = new T.Mesh(
        new T.PlaneGeometry(0.12, 0.12),
        new T.MeshBasicMaterial({
          map: selfHead.lens[idx].tex, transparent: true, depthWrite: false
        })
      );
      pupil.position.set(side * 0.115, 0, 0.195);
      selfHead.head.add(pupil);
      selfHead.pupils.push(pupil);
    });

    // ---- 개성 안테나 4종 (끝에 신호 램프)
    var style = p.id % 4;
    var tipMat = new T.MeshBasicMaterial({ color: 0xffd27a });
    if (style === 0) {
      var stalk = new T.Mesh(cylGeo(0.01, 0.012, 0.26, 8), this.darkMat);
      stalk.position.set(0, 0.26, -0.02);
      this.head.add(stalk);
      var tip = new T.Mesh(sphereGeo(0.026), tipMat);
      tip.position.set(0, 0.39, -0.02);
      this.head.add(tip);
      this.tips.push(tip);
    } else if (style === 1) {
      [-0.09, 0.09].forEach(function (sx) {
        var st = new T.Mesh(cylGeo(0.008, 0.01, 0.18, 6), self.darkMat);
        st.position.set(sx, 0.22, castZ(sx));
        self.head.add(st);
        var tp = new T.Mesh(sphereGeo(0.022), tipMat);
        tp.position.set(sx, 0.32, castZ(sx));
        self.head.add(tp);
        self.tips.push(tp);
      });
    } else if (style === 2) {
      var mast = new T.Mesh(cylGeo(0.01, 0.012, 0.16, 8), this.darkMat);
      mast.position.set(0, 0.21, -0.03);
      this.head.add(mast);
      var dish = new T.Mesh(cylGeo(0.09, 0.09, 0.012, 16), this.accentMat);
      dish.position.set(0, 0.3, -0.03);
      dish.rotation.x = -0.5;
      this.head.add(dish);
      var dtip = new T.Mesh(sphereGeo(0.025), tipMat);
      dtip.position.set(0, 0.33, 0.05);
      this.head.add(dtip);
      this.tips.push(dtip);
    } else {
      var stalk2 = new T.Mesh(cylGeo(0.012, 0.012, 0.13, 8), this.darkMat);
      stalk2.position.set(0, 0.19, -0.02);
      this.head.add(stalk2);
      var ball = new T.Mesh(sphereGeo(0.045), tipMat);
      ball.position.set(0, 0.28, -0.02);
      this.head.add(ball);
      this.tips.push(ball);
    }

    // ---- 바닥 그림자 + 선택 링
    this.shadow = new T.Mesh(
      new T.PlaneGeometry(1.0, 1.0),
      new T.MeshBasicMaterial({ color: 0x4a3428, map: shadowTex, transparent: true, depthWrite: false, opacity: 0.85 })
    );
    this.shadow.rotation.x = -Math.PI / 2;
    this.shadow.position.y = 0.012;
    this.group.add(this.shadow);

    this.ring = new T.Mesh(
      new T.TorusGeometry(0.44, 0.014, 8, 40),
      new T.MeshBasicMaterial({ color: 0xffc440, transparent: true, opacity: 0.9 })
    );
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.position.y = 0.02;
    this.ring.visible = false;
    this.group.add(this.ring);

    this.group.add(this.body);
    this.pickables = [chassis, housing];
    for (var pi = 0; pi < this.pickables.length; pi++) {
      this.pickables[pi].userData.petId = this.id;
    }

    // ---- 머리 위 이름·보유 금액 표 (v1.3.0 경제 HUD)
    this.labelCanvas = document.createElement('canvas');
    this.labelCanvas.width = 384;
    this.labelCanvas.height = 96;
    this.labelCtx = this.labelCanvas.getContext('2d');
    this.labelTex = new T.CanvasTexture(this.labelCanvas);
    this.labelTex.minFilter = T.LinearFilter;
    this.label = new T.Sprite(new T.SpriteMaterial({
      map: this.labelTex, transparent: true, depthWrite: false
    }));
    this.label.scale.set(1.42, 0.355, 1);
    this.label.position.set(0, 1.62, 0);
    this.group.add(this.label);

    // ---- 말풍선(내기 제안·판정) — 필요할 때만 보인다
    this.bubbleCanvas = document.createElement('canvas');
    this.bubbleCanvas.width = 512;
    this.bubbleCanvas.height = 160;
    this.bubbleCtx = this.bubbleCanvas.getContext('2d');
    this.bubbleTex = new T.CanvasTexture(this.bubbleCanvas);
    this.bubble = new T.Sprite(new T.SpriteMaterial({
      map: this.bubbleTex, transparent: true, depthWrite: false
    }));
    this.bubble.scale.set(1.9, 0.59, 1);
    this.bubble.position.set(0, 2.28, 0);
    this.bubble.visible = false;
    this.group.add(this.bubble);

    scene.add(this.group);
  };

  /** 참: 만 원 단위 금액 표기 — 1,024만 / 9,800원 */
  function moneyText(n) {
    n = Math.max(0, Math.round(n || 0));
    var s = String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    if (n >= 10000) {
      var man = Math.round(n / 10000);
      return String(man).replace(/\B(?=(\d{3})+(?!\d))/g, ',') + '만';
    }
    return s + '원';
  }

  /** 머리 위 이름·금액을 다시 그린다(금액이 바뀔 때만). */
  Robot.prototype.drawLabel = function (p) {
    var text = (p.role === 'referee' ? '심판 ' : (p.role === 'merchant' ? '상인 ' : '')) + p.name;
    var key = text + '|' + p.money;
    if (this.labelKey === key) return;
    this.labelKey = key;
    var g = this.labelCtx;
    var w = this.labelCanvas.width;
    var h = this.labelCanvas.height;
    g.clearRect(0, 0, w, h);
    var pad = 10;
    g.fillStyle = p.role === 'villager' || !p.role ? 'rgba(255,252,244,0.88)' : 'rgba(255,240,214,0.92)';
    var r = 22;
    g.beginPath();
    g.moveTo(pad + r, pad);
    g.lineTo(w - pad - r, pad);
    g.quadraticCurveTo(w - pad, pad, w - pad, pad + r);
    g.lineTo(w - pad, h - pad - r);
    g.quadraticCurveTo(w - pad, h - pad, w - pad - r, h - pad);
    g.lineTo(pad + r, h - pad);
    g.quadraticCurveTo(pad, h - pad, pad, h - pad - r);
    g.lineTo(pad, pad + r);
    g.quadraticCurveTo(pad, pad, pad + r, pad);
    g.fill();
    g.textBaseline = 'middle';
    g.textAlign = 'left';
    g.font = 'bold 36px "Noto Sans KR", Roboto, sans-serif';
    g.fillStyle = '#3a2e3c';
    g.fillText(text, pad + 18, h / 2);
    g.textAlign = 'right';
    g.fillStyle = p.money < 500000 ? '#b0402e' : '#1d5c3a';
    g.fillText(moneyText(p.money), w - pad - 18, h / 2);
    this.labelTex.needsUpdate = true;
  };

  /** 말풍선 한 줄 — 내기 제안·판정을 머리 위에 띄운다. */
  Robot.prototype.say = function (text, ms) {
    var g = this.bubbleCtx;
    var w = this.bubbleCanvas.width;
    var h = this.bubbleCanvas.height;
    g.clearRect(0, 0, w, h);
    g.fillStyle = 'rgba(255,252,244,0.95)';
    g.strokeStyle = 'rgba(150,120,90,0.35)';
    g.lineWidth = 4;
    var r = 28;
    g.beginPath();
    g.moveTo(6 + r, 6);
    g.lineTo(w - 6 - r, 6);
    g.quadraticCurveTo(w - 6, 6, w - 6, 6 + r);
    g.lineTo(w - 6, h - 6 - r);
    g.quadraticCurveTo(w - 6, h - 6, w - 6 - r, h - 6);
    g.lineTo(6 + r, h - 6);
    g.quadraticCurveTo(6, h - 6, 6, h - 6 - r);
    g.lineTo(6, 6 + r);
    g.quadraticCurveTo(6, 6, 6 + r, 6);
    g.closePath();
    g.fill();
    g.stroke();
    g.fillStyle = '#3a2e3c';
    g.font = 'bold 40px "Noto Sans KR", Roboto, sans-serif';
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    var msg = String(text || '');
    // 너무 길면 두 줄로 나눈다
    if (msg.length > 16) {
      var cut = msg.length >> 1;
      g.font = 'bold 34px "Noto Sans KR", Roboto, sans-serif';
      g.fillText(msg.slice(0, cut), w / 2, h / 2 - 26);
      g.fillText(msg.slice(cut), w / 2, h / 2 + 26);
    } else {
      g.fillText(msg, w / 2, h / 2);
    }
    this.bubbleTex.needsUpdate = true;
    this.bubble.visible = true;
    this.bubbleUntil = performance.now() + (ms || 2400);
  };

  function castZ(sx) { return sx > 0 ? 0.02 : -0.02; }

  Robot.prototype.apply = function (p, animate) {
    this.data = p;
    this.drawLabel(p);
    this.label.visible = labelsOn;
    this.target.x = p.x;
    this.target.y = p.y;
    this.target.z = p.z;
    this.targetFace = Math.PI / 2 - (p.face !== undefined ? p.face : 0);
    if (!animate) {
      this.cur.x = p.x;
      this.cur.y = p.y;
      this.cur.z = p.z;
      this.face = this.targetFace;
    }
    if (p.state.id !== this.stateId) {
      this.stateId = p.state.id;
      this.paint(p);
    }
    this.tint(p);
  };

  Robot.prototype.tint = function (p) {
    var c = p.state.color || [255, 200, 120];
    var a = p.state.accent || [255, 236, 180];
    if (this.stateColor !== c.join(',')) {
      this.stateColor = c.join(',');
      this.ledMat.color.setRGB(c[0] / 255, c[1] / 255, c[2] / 255);
      this.ledMat2.color.setRGB(
        Math.min(1, (c[0] + 60) / 255),
        Math.min(1, (c[1] + 60) / 255),
        Math.min(1, (c[2] + 60) / 255)
      );
      this.ring.material.color.setRGB(a[0] / 255, a[1] / 255, a[2] / 255);
      for (var i = 0; i < this.tips.length; i++) this.tips[i].material = this.ledMat;
      this.lensDirty = true;
    }
    this.gaugeVals = [
      clamp(p.energy || 0, 0, 1),
      clamp(p.confidence || 0, 0, 1),
      clamp((p.state.id % 4) / 3, 0.08, 1)
    ];
  };

  /** 가슴 LED 한 프레임 — 프레임이 바뀔 때만 다시 그린다. */
  Robot.prototype.drawChest = function (now) {
    var ch = this.data && this.data.chest;
    if (!ch || !CHEST || !CHEST.states) return;
    var entry = CHEST.states[ch.id] || CHEST.states[0];
    var fps = (entry.fps || 5) * (ch.speed || 1);
    var n = entry.f.length;
    var fi = Math.floor((now / 1000) * fps + (ch.phase || 0) * n) % n;
    var key = ch.id + '/' + ch.glow + '/' + ch.color.join(',');
    if (fi === this.chestFrame && key === this.chestKey) return;
    this.chestFrame = fi;
    this.chestKey = key;
    var g = this.chestCanvas.getContext('2d');
    var W = CHEST.w || 9;
    var H = CHEST.h || 7;
    var cell = this.chestCanvas.width / W;
    var frameStr = entry.f[fi];
    g.fillStyle = '#16131f';
    g.fillRect(0, 0, this.chestCanvas.width, this.chestCanvas.height);
    var c = ch.color;
    var glow = ch.glow === undefined ? 1 : ch.glow;
    for (var y = 0; y < H; y++) {
      for (var x = 0; x < W; x++) {
        var v = frameStr.charCodeAt(y * W + x) - 48;
        if (v > 0) {
          var k = (v / 9) * glow;
          g.fillStyle = 'rgba(' + Math.min(255, c[0] + 40) + ',' + Math.min(255, c[1] + 40) + ',' + Math.min(255, c[2] + 40) + ',' + (0.25 + 0.75 * k).toFixed(2) + ')';
        } else {
          g.fillStyle = 'rgba(255,255,255,0.06)';
        }
        g.fillRect(x * cell + 1, y * cell + 1, cell - 2, cell - 2);
      }
    }
    this.chestTex.needsUpdate = true;
  };

  Robot.prototype.paint = function (p) {
    var face = p.state.face || {};
    var c = p.state.color || [255, 200, 120];
    var hex = css(c);
    for (var i = 0; i < this.lens.length; i++) {
      this.lens[i].draw(face.eye || 'round', hex);
    }
    this.drawMouth(face.mouth || 'smile', face.mouthOpen || 0.2, face.mouthWidth || 1, hex);
  };

  Robot.prototype.drawMouth = function (mouth, open, width, hex) {
    var g = this.mouthCtx;
    var w = this.mouthCanvas.width;
    var h = this.mouthCanvas.height;
    g.clearRect(0, 0, w, h);
    g.strokeStyle = hex;
    g.fillStyle = hex;
    g.shadowColor = hex;
    g.shadowBlur = 10;
    g.lineWidth = 7;
    g.lineCap = 'round';
    var cx = w / 2;
    var cy = h / 2;
    var halfW = 40 * width;
    var o = open * 34;
    g.lineWidth = 11;
    g.shadowBlur = 16;
    switch (mouth) {
      case 'open_smile':
      case 'grin':
        g.beginPath();
        g.moveTo(cx - halfW, cy - 4);
        g.quadraticCurveTo(cx, cy + 8 + o * 1.4, cx + halfW, cy - 4);
        g.closePath();
        g.fill();
        break;
      case 'small_o':
        g.beginPath();
        g.arc(cx, cy, 8 + o * 0.6, 0, Math.PI * 2);
        g.fill();
        break;
      case 'gasp':
        g.beginPath();
        g.ellipse(cx, cy, 14, 18, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'wavy':
        g.beginPath();
        g.moveTo(cx - halfW, cy);
        g.bezierCurveTo(cx - halfW / 2, cy - 12, cx - 10, cy + 12, cx, cy);
        g.bezierCurveTo(cx + 10, cy - 12, cx + halfW / 2, cy + 12, cx + halfW, cy);
        g.stroke();
        break;
      case 'flat':
        g.beginPath();
        g.moveTo(cx - halfW * 0.7, cy);
        g.lineTo(cx + halfW * 0.7, cy);
        g.stroke();
        break;
      case 'pout':
        g.beginPath();
        g.arc(cx, cy + 8, 14, Math.PI * 1.15, Math.PI * 1.85);
        g.stroke();
        break;
      case 'frown':
        g.beginPath();
        g.arc(cx, cy + 16, 22, Math.PI * 1.2, Math.PI * 1.8);
        g.stroke();
        break;
      case 'cat':
        g.beginPath();
        g.arc(cx - 14, cy, 13, 0, Math.PI);
        g.arc(cx + 14, cy, 13, 0, Math.PI);
        g.stroke();
        break;
      case 'tongue':
        g.beginPath();
        g.arc(cx, cy - 2, 22, 0, Math.PI);
        g.stroke();
        g.beginPath();
        g.ellipse(cx + 8, cy + 12, 9, 12, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'munch':
        g.beginPath();
        g.arc(cx, cy, 12, 0, Math.PI * 2);
        g.stroke();
        g.beginPath();
        g.arc(cx, cy, 5, 0, Math.PI * 2);
        g.fill();
        break;
      case 'yawn':
        g.beginPath();
        g.ellipse(cx, cy, 16, 8 + o * 0.7, 0, 0, Math.PI * 2);
        g.fill();
        break;
      case 'smirk':
        g.beginPath();
        g.moveTo(cx - halfW * 0.7, cy + 2);
        g.quadraticCurveTo(cx, cy + 4 + o, cx + halfW, cy - 8);
        g.stroke();
        break;
      case 'smile':
      default:
        g.beginPath();
        g.arc(cx, cy - 6, halfW * 0.7, Math.PI * 0.18, Math.PI * 0.82);
        g.stroke();
        break;
    }
    this.mouthTex.needsUpdate = true;
  };

  Robot.prototype.headWorld = function (target) {
    return this.head.getWorldPosition(target);
  };
  Robot.prototype.tipWorld = function (target) {
    if (this.tips.length === 0) return this.headWorld(target);
    return this.tips[0].getWorldPosition(target);
  };

  Robot.prototype.update = function (dt, now, isSelected, talk, otherPos, lookAtCamera) {
    var p = this.data;
    if (!p) return;
    var st = p.state;
    var moving = Math.abs(this.target.x - this.cur.x) + Math.abs(this.target.z - this.cur.z);
    this.cur.x = approach(this.cur.x, this.target.x, 3.4, dt);
    this.cur.y = approach(this.cur.y, this.target.y, 8, dt);
    this.cur.z = approach(this.cur.z, this.target.z, 3.4, dt);
    var dx = this.cur.x - this.lastX;
    var dz = this.cur.z - this.lastZ;
    var step = Math.sqrt(dx * dx + dz * dz);
    this.speed = approach(this.speed, step / Math.max(dt, 0.001), 6, dt);
    this.lastX = this.cur.x;
    this.lastZ = this.cur.z;

    var face = this.targetFace;
    if (talk && otherPos) {
      face = Math.atan2(otherPos.x - this.cur.x, otherPos.z - this.cur.z);
    } else if (this.speed > 0.02 && step > 0.0002) {
      face = Math.atan2(dx, dz);
    }
    this.face = this.face + wrapAngle(face - this.face) * clamp(1 - Math.exp(-7 * dt), 0, 1);

    var bob = Math.abs(Math.sin((now * 0.001) * (1.4 + (st.motion.bounce || 0) * 2.2) + this.pulse)) *
      (0.008 + 0.035 * (st.motion.bounce || 0));
    var tremor = st.motion.tremor ? (Math.random() - 0.5) * st.motion.tremor * 0.02 : 0;
    this.group.position.set(this.cur.x + tremor, this.cur.y + bob, this.cur.z);
    this.group.rotation.y = this.face;

    // 통통 튀는 몸
    this.body.position.y = Math.abs(Math.sin(now * 0.001 * (1.1 + (st.motion.breathHz || 1) * 0.5))) * 0.012;
    this.body.rotation.z = Math.sin(now * 0.0009 + this.pulse) * 0.012;

    // 고개: 상대 로봇 또는 카메라를 본다
    var headYaw = 0;
    var headPitch = 0;
    if (talk && otherPos) {
      var toPartner = wrapAngle(Math.atan2(otherPos.x - this.cur.x, otherPos.z - this.cur.z) - this.face);
      headYaw = clamp(toPartner, -0.9, 0.9) * 0.55;
      headPitch = 0.12;
    } else if (lookAtCamera) {
      headYaw = clamp(wrapAngle(Math.atan2(camera.position.x - this.cur.x, camera.position.z - this.cur.z) - this.face), -0.8, 0.8);
      headPitch = 0.08;
    }
    this.head.rotation.y = approach(this.head.rotation.y, headYaw, 5, dt);
    this.head.rotation.x = approach(this.head.rotation.x, headPitch, 5, dt);
    this.head.rotation.z = -((st.motion.tilt || 0) * Math.PI / 180) * 0.6 +
      Math.sin(now * 0.001 * 1.6 + this.pulse) * 0.02;

    // 눈 깜빡임 — 렌즈 안 LED 가 셔터처럼 닫힌다.
    var rate = st.motion.blinkRate || 1;
    var period = 3.6 / Math.max(0.05, rate);
    var phase = ((now * 0.001 + this.pulse) % period) / period;
    var open = 1;
    if (phase > 0.93) open = Math.abs(Math.cos(((phase - 0.93) / 0.07) * Math.PI));
    for (var i = 0; i < this.pupils.length; i++) {
      this.pupils[i].scale.y = Math.max(0.08, open);
      this.pupils[i].position.y = talk ? Math.sin(now * 0.004 + i) * 0.008 : 0;
    }

    // 팔 자세 — 감정의 tail/paw 를 집게 팔로 옮긴다.
    var pose = this.armPose(st.tail || 'wag', st.tailWag || 0.5, st.paw || 0.2, now);
    for (var a = 0; a < this.arms.length; a++) {
      var arm = this.arms[a];
      var side = arm.userData.side;
      arm.rotation.x = approach(arm.rotation.x, pose.x, 6, dt);
      arm.rotation.z = approach(arm.rotation.z, pose.z * side + pose.sway * Math.sin(now * 0.001 * 6 + a), 6, dt);
    }

    // 궤도 바퀴 회전
    var roll = this.speed * dt * 3.2;
    for (var w = 0; w < this.wheels.length; w++) {
      this.wheels[w].rotation.x += roll;
    }

    // 안테나 램프 — 신호를 보낼 때 깜빡인다.
    var blink = 0.55 + 0.45 * Math.abs(Math.sin(now * 0.001 * 4 + this.pulse));
    this.pulseLevel = blink;
    this.signalGlow = this.signalGlow === undefined ? 0 : this.signalGlow;
    var tipScale = 1 + this.signalGlow * 0.9;
    for (var t2 = 0; t2 < this.tips.length; t2++) {
      var tip = this.tips[t2];
      tip.scale.setScalar(tipScale * (this.tips.length > 1 ? 0.8 + blink * 0.2 : 1));
    }

    // 가슴 LED 창 — 지금 마음을 점 애니메이션으로
    this.drawChest(now);

    // 선택 링
    this.ring.visible = isSelected;
    if (isSelected) {
      var rs = 1 + Math.sin(now * 0.004) * 0.06;
      this.ring.scale.setScalar(rs);
      this.ring.material.opacity = 0.55 + 0.35 * Math.abs(Math.sin(now * 0.002));
    }

    this.shadow.material.opacity = 0.85 - clamp(this.cur.y * 3, 0, 0.4);
    this.shadow.position.y = 0.012 - this.cur.y;

    // 말풍선은 시간이 지나면 사라진다.
    if (this.bubble && this.bubble.visible && this.bubbleUntil && now > this.bubbleUntil) {
      this.bubble.visible = false;
    }
  };

  Robot.prototype.armPose = function (tail, wag, paw, now) {
    var x = 0.12;
    var z = 0.14;
    var sway = 0.1 * wag;
    switch (tail) {
      case 'up':
        x = -1.05 - paw * 0.35;
        z = 0.16;
        break;
      case 'curl':
        x = -0.35;
        z = -0.12;
        break;
      case 'wag':
        x = -0.12 - paw * 0.42;
        z = 0.1;
        sway = 0.28 * wag;
        break;
      case 'swish':
        x = -0.1;
        z = 0.14;
        sway = 0.42 * wag;
        break;
      case 'droop':
        x = 0.22;
        z = 0.05;
        sway = 0.04;
        break;
      case 'tuck':
        x = 0.35;
        z = -0.2;
        sway = 0.02;
        break;
      default:
        x = 0.15;
        z = 0.25;
    }
    return { x: x, z: z, sway: sway };
  };

  // ---------------------------------------------------------------- 월드 상태
  var world = { pets: [], talk: [], selected: 0, clock: 0, tick: 0, ok: false, race: null, shop: null };
  var rigs = [];
  var rigById = {};
  var selected = 0;
  var focus = false;
  var listening = false;
  var glanceUntil = 0;
  var soundOn = false;
  var labelsOn = true;
  var hudOn = false;
  var talkFx = {};
  var lastTalkSeqs = {};

  function ensureRig(p) {
    if (rigById[p.id]) return rigById[p.id];
    var rig = new Robot(p);
    rigById[p.id] = rig;
    rigs.push(rig);
    return rig;
  }

  function applyWorld(obj, animate) {
    if (!obj || !obj.ok) return;
    world = obj;
    world.talk = obj.talk || [];
    world.race = obj.race || null;
    for (var i = 0; i < obj.pets.length; i++) {
      var p = obj.pets[i];
      var rig = ensureRig(p);
      rig.apply(p, animate !== false && rig.stateId !== -1);
      // 집 단계 — 1 오두막 / 2 2층집 / 3 정원집 / 4 저택
      if (p.role !== 'referee' && p.role !== 'merchant' && houses[p.id] && houses[p.id].setTier) {
        houses[p.id].setTier(p.house || 1);
      }
    }
    selected = obj.selected | 0;
    var sel = rigById[selected];
    if (sel) {
      // 선택한 로봇의 색을 마을 조명에 은은하게 놁인다.
      var a = sel.data.state.accent || [255, 220, 150];
      glowLight.color.setRGB(a[0] / 255, a[1] / 255, a[2] / 255);
    }
    syncTalks(world.talk);
    syncRaceInfo();
    renderHud();
    updateShopSigns(obj.shops);
    syncDeals(obj.deals || []);
    renderLedger();
    renderRaceBar();
    renderWhy(obj.heard);
    renderClock(obj.time);
    updateChip();
    updateWho();
    if (interior.open) refreshInterior();
  }

  // ---------------------------------------------------------------- 자산 HUD
  function escHtml(s) {
    return String(s === undefined || s === null ? '' : s)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }

  function renderHud() {
    if (!hudOn) return;
    var rowsEl = document.getElementById('hud-rows');
    if (!rowsEl) return;
    var list = (world.pets || []).slice().sort(function (a, b) {
      return (b.worth || 0) - (a.worth || 0);
    });
    var html = '';
    for (var i = 0; i < list.length; i++) {
      var p = list[i];
      var badge = p.role === 'referee' ? '심판 ' : (p.role === 'merchant' ? '상인 ' : '');
      var rec = p.races > 0 ? (p.wins + '승/' + p.races + '전') : '—';
      html += '<div class="row"><span class="nm">' + escHtml(badge + p.name) + '</span>'
        + '<span class="mn">' + escHtml(moneyText(p.money)) + '</span>'
        + '<span class="dt">' + escHtml((p.houseName || '오두막') + ' · ' + (p.gearName || '없음') + ' · ' + rec) + '</span></div>';
    }
    rowsEl.innerHTML = html;
    var head = document.getElementById('hud-head');
    if (head) head.textContent = '💰 마을 자산 ' + moneyText(world.totalWorth || 0);
    var foot = document.getElementById('hud-foot');
    if (foot) {
      var r = world.race;
      var raceTxt = r
        ? (r.phase === 'done' ? r.note : (r.aName + ' vs ' + r.bName + ' · ' +
            Math.round(Math.max(r.progressA || 0, r.progressB || 0) * 100) + '%'))
        : '아직 없음';
      foot.textContent = '경기 ' + (world.racesRun || 0) + '회 · 상점 매출 '
        + moneyText((world.shop && world.shop.revenue) || 0) + ' · ' + raceTxt;
    }
  }

  function setHud(on) {
    hudOn = !!on;
    var el = document.getElementById('hud');
    if (el) el.hidden = !hudOn;
    renderHud();
  }

  // ---------------------------------------------------------------- 트랙 내기 중계
  var raceSeen = { seq: -1, phase: '' };

  function syncRaceInfo() {
    var r = world.race;
    if (!r) {
      raceSeen.seq = -1;
      raceSeen.phase = '';
      return;
    }
    if (r.seq === raceSeen.seq && r.phase === raceSeen.phase) return;
    raceSeen.seq = r.seq;
    raceSeen.phase = r.phase;
    var pa = rigById[r.aId];
    var pb = rigById[r.bId];
    if (r.phase === 'call') {
      var prop = r.proposer === 0 ? pa : pb;
      var other = r.proposer === 0 ? pb : pa;
      if (prop) prop.say('트랙 내기 한 판 할래?', 2600);
      if (other) {
        setTimeout(function () {
          other.say('콜!', 2200);
        }, 800);
      }
      playChirp();
    } else if (r.phase === 'run') {
      if (pa) pa.say('출발!', 1700);
      if (pb) pb.say('출발!', 1700);
    } else if (r.phase === 'done') {
      var win = rigById[r.winnerId];
      var lose = r.winnerId === r.aId ? pb : pa;
      if (win) win.say(r.note, 3600);
      if (lose) lose.say('아쉽다…', 2400);
    }
  }

  // ---------------------------------------------------------------- 신호 대화 연출
  function arcPoint(p0, p1, s, lift) {
    var mid = p0.clone().lerp(p1, 0.5);
    mid.y += lift;
    var a = p0.clone().lerp(mid, s);
    var b = mid.clone().lerp(p1, s);
    return a.lerp(b, s);
  }

  function syncTalks(talks) {
    var alive = {};
    for (var i = 0; i < talks.length; i++) {
      var t = talks[i];
      alive[t.seq] = true;
      if (!talkFx[t.seq]) talkFx[t.seq] = makeTalkFx(t);
      if (!lastTalkSeqs[t.seq]) {
        lastTalkSeqs[t.seq] = true;
        // 새 대화 — 안테나 비프를 실제로 울린다(소리 켠 경우만).
        var span = Math.max(1.2, t.span || 4.2);
        playSignal(t.signalPattern, t.signalTone, 0.05);
        playSignal(t.replyPattern, t.replyTone, Math.min(span * 0.55, 2.6) / 1);
      }
    }
    for (var k in talkFx) {
      if (!alive[k]) {
        var fx = talkFx[k];
        if (fx.parent) scene.remove(fx.parent);
        delete talkFx[k];
      }
    }
    for (var k2 in lastTalkSeqs) {
      if (!alive[k2]) delete lastTalkSeqs[k2];
    }
  }

  function makeTalkFx(t) {
    var g = new T.Group();
    var orbColor = new T.Color(0xfff0b0);
    function makeOrb(color) {
      var m = new T.Mesh(
        sphereGeo(0.045),
        new T.MeshBasicMaterial({ color: color, transparent: true, opacity: 0.95 })
      );
      var halo = new T.Mesh(
        sphereGeo(0.09),
        new T.MeshBasicMaterial({ color: color, transparent: true, opacity: 0.22 })
      );
      m.add(halo);
      g.add(m);
      return m;
    }
    var outOrb = makeOrb(0xfff2b8);
    var inOrb = makeOrb(0xc9e9ff);
    var lineGeo = new T.BufferGeometry();
    var pts = new Float32Array(3 * 28);
    lineGeo.setAttribute('position', new T.BufferAttribute(pts, 3));
    var line = new T.Line(lineGeo, new T.LineBasicMaterial({
      color: 0xffe9a0, transparent: true, opacity: 0.0, blending: T.AdditiveBlending
    }));
    g.add(line);
    var ringMesh = new T.Mesh(
      new T.RingGeometry(0.16, 0.24, 28),
      new T.MeshBasicMaterial({
        color: 0xffe0a0, transparent: true, opacity: 0, side: T.DoubleSide,
        blending: T.AdditiveBlending, depthWrite: false
      })
    );
    ringMesh.rotation.x = -Math.PI / 2;
    g.add(ringMesh);
    var glyphColorHex = '#e8a93c';
    var sTex = glyphTexture(SIGNAL_GLYPH[t.signalGlyph] || 'note', glyphColorHex);
    var rTex = glyphTexture(SIGNAL_GLYPH[t.replyGlyph] || 'note', '#3f86bd');
    var sSprite = new T.Sprite(new T.SpriteMaterial({ map: sTex, transparent: true, depthWrite: false }));
    sSprite.scale.set(0.64, 0.64, 1);
    var rSprite = new T.Sprite(new T.SpriteMaterial({ map: rTex, transparent: true, depthWrite: false }));
    rSprite.scale.set(0.54, 0.54, 1);
    g.add(sSprite);
    g.add(rSprite);
    scene.add(g);
    return {
      parent: g, line: line, linePts: pts, outOrb: outOrb, inOrb: inOrb, ring: ringMesh,
      sSprite: sSprite, rSprite: rSprite, seq: t.seq, born: performance.now()
    };
  }

  function updateTalkFx(dt, now) {
    var talks = world.talk || [];
    for (var i = 0; i < talks.length; i++) {
      var t = talks[i];
      var fx = talkFx[t.seq];
      var a = rigById[t.fromId];
      var b = rigById[t.toId];
      if (!fx || !a || !b) continue;
      var p0 = a.tipWorld(new T.Vector3());
      var p1 = b.headWorld(new T.Vector3());
      p1.y += 0.42; // 머리 위 허공 — 머리 모델에 가리지 않게
      var s0 = 0.42;
      var s1 = 0.75;
      var prog = clamp((now - fx.born) / (Math.max(1.2, t.span) * 1000), 0, 1);
      // 송신 파동
      if (prog < s0) {
        var u = prog / s0;
        fx.outOrb.visible = true;
        fx.inOrb.visible = false;
        fx.outOrb.position.copy(arcPoint(p0, p1, u, 0.55));
        fx.outOrb.scale.setScalar(0.7 + Math.sin(u * Math.PI) * 0.7);
        fx.outOrb.material.opacity = 0.95;
        drawLine(fx, p0, p1, u, 0.55, 0.55);
        a.signalGlow = 1;
      } else if (prog < s1) {
        var v = (prog - s0) / (s1 - s0);
        fx.outOrb.visible = false;
        fx.inOrb.visible = true;
        // 수신 로봇 머리에서 잠깐 머무는 반짝임 → 답신 시작
        fx.inOrb.position.copy(p1);
        fx.inOrb.position.y += 0.06 + Math.sin(v * Math.PI) * 0.12;
        fx.inOrb.scale.setScalar(0.6 + Math.sin(v * Math.PI) * 0.8);
        fx.inOrb.material.opacity = 0.9;
        drawLine(fx, p0, p1, 1, 0.55, 0.18 * (1 - v));
        b.signalGlow = 1;
        fx.ring.material.opacity = Math.sin(v * Math.PI) * 0.55;
        fx.ring.scale.setScalar(1 + v * 1.6);
        fx.ring.position.set((p0.x + p1.x) / 2, 0.05, (p0.z + p1.z) / 2);
      } else {
        var w = (prog - s1) / (1 - s1);
        fx.outOrb.visible = false;
        fx.inOrb.visible = true;
        fx.inOrb.position.copy(arcPoint(p1, p0, w, 0.5));
        fx.inOrb.scale.setScalar(0.75 + Math.sin(w * Math.PI) * 0.5);
        fx.inOrb.material.opacity = 0.9 * (1 - w * 0.6);
        drawLine(fx, p1, p0, w, 0.5, 0.5 * (1 - w));
        fx.ring.material.opacity = 0;
        b.signalGlow = 0.8;
      }
      fx.outOrb.scale.setScalar(fx.outOrb.visible ? fx.outOrb.scale.x : 1);
      a.signalGlow = Math.max(0, (a.signalGlow || 0) - dt * 2.4);
      b.signalGlow = Math.max(0, (b.signalGlow || 0) - dt * 2.4);

      // 머리 위 기호 — 사람 말풍선 대신 짧은 신호 아이콘만.
      var hp = a.headWorld(new T.Vector3());
      hp.y += 0.72 + Math.sin(prog * Math.PI) * 0.1;
      fx.sSprite.position.copy(hp);
      fx.sSprite.material.opacity = clamp(Math.sin(clamp(prog / 0.5, 0, 1) * Math.PI * 0.9), 0, 1);
      fx.sSprite.material.rotation = Math.sin(prog * 3) * 0.12;
      var hp2 = b.headWorld(new T.Vector3());
      hp2.y += 0.72 + Math.sin(prog * Math.PI) * 0.1;
      fx.rSprite.position.copy(hp2);
      var rp = clamp((prog - 0.45) / 0.4, 0, 1);
      fx.rSprite.material.opacity = Math.sin(rp * Math.PI) * 0.95;
      fx.rSprite.material.rotation = Math.sin(prog * 3 + 1) * 0.12;
      if (prog > 0.98) {
        var fade = clamp(1 - (prog - 0.98) / 0.02, 0, 1);
        fx.sSprite.material.opacity *= fade;
        fx.rSprite.material.opacity *= fade;
      }
    }
    // 대화 중인 로봇의 안테나 램프는 밝게
    for (var r = 0; r < rigs.length; r++) {
      var rig = rigs[r];
      if (rig.signalGlow) {
        for (var ti = 0; ti < rig.tips.length; ti++) {
          rig.tips[ti].scale.setScalar(1 + rig.signalGlow * 1.1);
        }
      }
    }
  }

  function drawLine(fx, from, to, s, lift, alpha) {
    var n = 28;
    for (var i = 0; i < n; i++) {
      var u = (i / (n - 1)) * clamp(s, 0, 1);
      var p = arcPoint(from, to, u, lift);
      fx.linePts[i * 3] = p.x;
      fx.linePts[i * 3 + 1] = p.y;
      fx.linePts[i * 3 + 2] = p.z;
    }
    fx.line.geometry.attributes.position.needsUpdate = true;
    fx.line.material.opacity = alpha;
  }

  // ---------------------------------------------------------------- 상태 이펙트
  var effects = [];
  function spawnEffect(rig, kind, colorHex) {
    var tex = glyphTexture(GLYPH_BY_EFFECT[kind] || 'note', colorHex || '#ffd27a');
    var sp = new T.Sprite(new T.SpriteMaterial({ map: tex, transparent: true, depthWrite: false }));
    var base = rig.headWorld(new T.Vector3());
    sp.position.set(base.x + (Math.random() - 0.5) * 0.3, base.y + 0.35, base.z + (Math.random() - 0.5) * 0.2);
    var sc = 0.16 + Math.random() * 0.1;
    sp.scale.set(sc, sc, 1);
    scene.add(sp);
    effects.push({ sprite: sp, life: 0, ttl: 1.6 + Math.random() * 1.2, vy: 0.32 + Math.random() * 0.2, sc: sc });
  }
  function updateEffects(dt) {
    for (var i = effects.length - 1; i >= 0; i--) {
      var e = effects[i];
      e.life += dt;
      e.sprite.position.y += e.vy * dt;
      var k = e.life / e.ttl;
      e.sprite.material.opacity = k < 0.2 ? k / 0.2 : (k > 0.65 ? (1 - k) / 0.35 : 1);
      e.sprite.position.x += Math.sin(e.life * 3 + i) * 0.02 * dt * 10;
      if (k >= 1) {
        scene.remove(e.sprite);
        e.sprite.material.dispose();
        effects.splice(i, 1);
      }
    }
  }

  // ---------------------------------------------------------------- 소리 (Web Audio)
  var audio = { ctx: null, master: null };
  function ensureAudio() {
    if (!audio.ctx) {
      var AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      try {
        audio.ctx = new AC();
        audio.master = audio.ctx.createGain();
        audio.master.gain.value = 0.16;
        audio.master.connect(audio.ctx.destination);
      } catch (e) {
        return null;
      }
    }
    if (audio.ctx.state === 'suspended') {
      audio.ctx.resume();
    }
    return audio.ctx;
  }
  function beep(freq, start, dur, type, gain) {
    var ctx = audio.ctx;
    var o = ctx.createOscillator();
    var g = ctx.createGain();
    o.type = type || 'sine';
    o.frequency.setValueAtTime(freq, start);
    o.frequency.exponentialRampToValueAtTime(Math.max(60, freq * 0.92), start + dur);
    g.gain.setValueAtTime(0.0001, start);
    g.gain.exponentialRampToValueAtTime(gain || 0.9, start + 0.012);
    g.gain.exponentialRampToValueAtTime(0.0001, start + dur);
    o.connect(g);
    g.connect(audio.master);
    o.start(start);
    o.stop(start + dur + 0.02);
  }
  function playPattern(pattern, tone, delay) {
    if (!soundOn) return;
    var ctx = ensureAudio();
    if (!ctx || !pattern || !pattern.length) return;
    var base = 250 + clamp(tone || 0.5, 0, 1) * 560;
    var t = ctx.currentTime + (delay || 0.02);
    for (var i = 0; i < pattern.length; i++) {
      var ratio = pattern[i][0];
      var dur = pattern[i][1];
      if (!dur || dur <= 0) continue;
      beep(base * ratio, t, dur, i % 2 ? 'triangle' : 'sine', 0.5);
      t += dur * 0.92;
    }
  }
  function playSignal(pattern, tone, delay) {
    playPattern(pattern, tone, delay || 0.05);
  }
  function playTap() {
    if (!soundOn) return;
    var ctx = ensureAudio();
    if (!ctx) return;
    var t = ctx.currentTime + 0.01;
    beep(720, t, 0.07, 'triangle', 0.35);
    beep(1080, t + 0.07, 0.09, 'sine', 0.3);
  }
  function playListen() {
    if (!soundOn) return;
    var ctx = ensureAudio();
    if (!ctx) return;
    var t = ctx.currentTime + 0.02;
    beep(520, t, 0.08, 'sine', 0.3);
    beep(660, t + 0.08, 0.08, 'sine', 0.3);
    beep(880, t + 0.16, 0.12, 'triangle', 0.3);
  }
  // 사용자가 말을 걸었을 때 10마리가 짧게 화답하는 소리
  function playChirp() {
    if (!soundOn) return;
    var ctx = ensureAudio();
    if (!ctx) return;
    var t = ctx.currentTime + 0.02;
    beep(700, t, 0.06, 'triangle', 0.28);
    beep(940, t + 0.06, 0.07, 'sine', 0.26);
    beep(1240, t + 0.13, 0.1, 'triangle', 0.22);
  }
  function setSound(on) {
    soundOn = !!on;
    if (soundOn) {
      ensureAudio();
      var sBtn = document.querySelector('#icons button[data-act="sound"]');
      if (sBtn) { sBtn.classList.add('on'); sBtn.textContent = '🔊'; }
      if (soundBtn) {
        soundBtn.classList.add('on');
        soundBtn.textContent = '🔊';
        soundBtn.setAttribute('aria-label', '소리 끄기');
      }
      playListen();
    } else {
      var sBtn2 = document.querySelector('#icons button[data-act="sound"]');
      if (sBtn2) { sBtn2.classList.remove('on'); sBtn2.textContent = '🔇'; }
      if (soundBtn) {
        soundBtn.classList.remove('on');
        soundBtn.textContent = '🔇';
        soundBtn.setAttribute('aria-label', '소리 켜기');
      }
    }
  }
  if (soundBtn) {
    soundBtn.addEventListener('click', function (e) {
      e.stopPropagation();
      setSound(!soundOn);
    });
  }

  // ---------------------------------------------------------------- 카메라 조작
  // 지도 앱처럼: 두 손가락으로 끌면 이동 · 벌리면 확대 · 비틀면 회전(동시에), 손가락 아래 바닥이 그대로 따라온다.
  // 한 손가락: 기울이기 · 돌리기. 손으로 움직인 뒤에는 자동 시점(경기 중계 등)이 끼어들지 않는다 — [🏘] 로 전체 시야.
  var HOME_CAM = { dist: 100.0, pitch: 0.68, look: new T.Vector3(GCX + 1.0, 0.8, 1.0) };
  var cam = { yaw: 0.0, pitch: HOME_CAM.pitch, dist: HOME_CAM.dist, targetYaw: 0.0, targetPitch: HOME_CAM.pitch, targetDist: HOME_CAM.dist };
  var MIN_DIST = 2.4;
  var MAX_DIST = 110.0;
  var raceViewOn = false;
  var lookAt = HOME_CAM.look.clone();
  var lookTarget = HOME_CAM.look.clone();
  var wasFocus = false;
  var debugHold = false;
  var manualUntil = 0;   // 손으로 시점을 옮긴 뒤 자동 시점을 쉬는 시각
  var manual = false;    // 손으로 옮긴 시점을 유지 중
  var touching = false;  // 손가락이 화면에 닿아 있는 동안은 부드럽게 따라가지 않고 바로 움직인다
  var tour = null;       // 잠깐 다른 곳을 보여 주는 연출(집 완공 등)
  var pointers = {};
  var gesture = null;    // 두 손가락 제스처의 직전 상태
  // ---- 로봇 뷰(1인칭) — 로봇 눈높이·건물 문 안. 벽은 뚫지 않고 문으로만 드나든다.
  var robotView = { on: false, kind: '', id: 0, pos: new T.Vector3(), yaw: 0, pitch: 0, follow: false, label: '' };
  var rvLight = null;
  var RV_EYE = 1.45;

  /** 건물 로컬 (u: 정면, v: 오른쪽) → 월드 [x,z]. */
  function bldAt(b, u, v) {
    return [
      b.cx + (-Math.sin(b.angle)) * u + Math.cos(b.angle) * v,
      b.cz + (-Math.cos(b.angle)) * u + (-Math.sin(b.angle)) * v
    ];
  }

  function robotDir(yaw, pitch) {
    var cp = Math.cos(pitch);
    return new T.Vector3(Math.sin(yaw) * cp, Math.sin(pitch), Math.cos(yaw) * cp);
  }

  // ---- 1인칭 충돌 — 건물 벽·가구를 한 목록으로
  var rvSolids = [];
  (function () {
    BLDS.forEach(function (b) {
      (b.walls || []).forEach(function (w) { rvSolids.push([w[0], w[1], w[2], w[3], w[4]]); });
      (b.solids || []).forEach(function (f) { rvSolids.push([f[0], f[1], f[2], f[3], f[4]]); });
    });
  })();

  function rvInside(x, z, r) {
    for (var i = 0; i < rvSolids.length; i++) {
      var w = rvSolids[i];
      var dx = x - w[0], dz = z - w[1];
      var sa = Math.sin(w[2]), ca = Math.cos(w[2]);
      var u = dx * -sa + dz * -ca;
      var v = dx * ca + dz * -sa;
      if (Math.abs(u) < w[4] + r && Math.abs(v) < w[3] + r) return true;
    }
    return false;
  }

  /** 1인칭으로 (dx,dz) 만큼 — 벽에 막히면 미끄러진다. */
  function rvMove(dx, dz) {
    var len = Math.hypot(dx, dz);
    if (len < 1e-6) return;
    var n = Math.max(1, Math.min(32, Math.ceil(len / 0.12)));
    var sx = dx / n, sz = dz / n;
    for (var k = 0; k < n; k++) {
      if (!rvInside(robotView.pos.x + sx, robotView.pos.z + sz, 0.3)) {
        robotView.pos.x += sx;
        robotView.pos.z += sz;
      } else if (!rvInside(robotView.pos.x + sx, robotView.pos.z, 0.3)) {
        robotView.pos.x += sx;
      } else if (!rvInside(robotView.pos.x, robotView.pos.z + sz, 0.3)) {
        robotView.pos.z += sz;
      } else {
        break;
      }
    }
    robotView.pos.x = clamp(robotView.pos.x, GX0 + 1, GX1 - 1);
    robotView.pos.z = clamp(robotView.pos.z, -GZ + 1, GZ - 1);
  }

  /** 시점을 넘겨 볼 차례 — 로봇 15마리 + 공장 + 은행. */
  function rvTargets() {
    var list = [];
    for (var i = 0; i < rigs.length; i++) {
      list.push({ kind: 'robot', id: rigs[i].id, name: (rigs[i].data && rigs[i].data.name) || '로봇' });
    }
    list.push({ kind: 'factory', name: '협동조합 공장' });
    list.push({ kind: 'bank', name: '마을 은행' });
    return list;
  }

  function enterRobotView(kind, opt) {
    opt = opt || {};
    rvLightOff();
    if (interior.open) closeInterior();
    var label = '';
    robotView.follow = false;
    if (kind === 'factory' && FC) {
      var fb = BLDS[FC.building || 0] || {};
      // 문으로 들어와 서서 U자 통로를 따라 본다.
      var fp = bldAt(fb, 4.1, 3.0);
      var fa = bldAt(fb, -3.4, 1.6);
      robotView.pos.set(fp[0], RV_EYE + 0.1, fp[1]);
      robotView.yaw = Math.atan2(fa[0] - fp[0], fa[1] - fp[1]);
      robotView.kind = 'factory';
      label = '🏭 협동조합 공장 안';
    } else if (kind === 'bank' && BK) {
      var bb = BLDS[BK.building || 1] || {};
      var bp = bldAt(bb, 3.4, -3.2);
      var ba = bldAt(bb, 0.2, 1.6);
      robotView.pos.set(bp[0], RV_EYE + 0.1, bp[1]);
      robotView.yaw = Math.atan2(ba[0] - bp[0], ba[1] - bp[1]);
      robotView.kind = 'bank';
      label = '🏦 마을 은행 안';
    } else if (kind === 'house') {
      var owner = opt.owner | 0;
      var hb = owner < 10 ? BLDS[2 + owner] : BLDS[12 + (owner - 10)];
      if (!hb) return;
      var di = hb.doorIn || [hb.cx, hb.cz];
      robotView.pos.set(di[0], RV_EYE + 0.1, di[1]);
      robotView.yaw = Math.atan2(hb.cx - di[0], hb.cz - di[1]);
      robotView.kind = 'house';
      robotView.id = owner;
      label = '🏠 ' + (rigById[owner] && rigById[owner].data ? rigById[owner].data.name : '집') + '의 집 안';

      // 주인을 집으로 불러 함께 들어간다.
      if (owner < 10 && window.PetBridge && window.PetBridge.visitHouse) {
        try { window.PetBridge.visitHouse(owner); } catch (e) { /* ignore */ }
      }
    } else {
      var id = opt.id !== undefined ? opt.id : selected;
      var rig = rigById[id];
      if (!rig) { toast('먼저 로봇을 골라 주세요'); return; }
      selected = id;
      robotView.pos.set(rig.cur.x, RV_EYE, rig.cur.z);
      robotView.yaw = (rig.data && rig.data.face !== undefined) ? rig.data.face : 0;
      robotView.kind = 'robot';
      robotView.id = id;
      robotView.follow = true;
      label = '🕶 ' + ((rig.data && rig.data.name) || '로봇') + '의 눈높이';
    }
    robotView.pitch = 0;
    robotView.label = label;
    robotView.on = true;
    // 머리 전등 — 실내(집·공장·은행)에서도 발밑이 보이게.
    rvLightOff();
    rvLight = new T.PointLight(0xfff2dc, 0.75, 11);
    rvLight.position.copy(robotView.pos);
    scene.add(rvLight);
    camera.fov = 64;
    camera.updateProjectionMatrix();
    for (var li = 0; li < rigs.length; li++) rigs[li].label.visible = false;
    document.body.classList.add('viewing');
    var vb = document.getElementById('viewbar');
    if (vb) vb.hidden = false;
    var hint = document.getElementById('view-hint');
    if (hint) hint.textContent = label + ' · ◀ ▶ 로 시점 넘기기';
    takeControl();
    manualUntil = Infinity;
    playTap();
  }

  function rvLightOff() {
    if (rvLight) {
      scene.remove(rvLight);
      rvLight = null;
    }
  }

  function exitRobotView() {
    if (!robotView.on) return;
    rvLightOff();
    robotView.on = false;
    robotView.kind = '';
    robotView.follow = false;
    camera.fov = 42.5;
    camera.updateProjectionMatrix();
    for (var li = 0; li < rigs.length; li++) rigs[li].label.visible = labelsOn;
    document.body.classList.remove('viewing');
    var vb = document.getElementById('viewbar');
    if (vb) vb.hidden = true;
    homeView();
  }

  /** [◀][▶] — 15마리와 공장·은행 시점을 차례로 넘긴다. */
  function rvCycle(dir) {
    var list = rvTargets();
    if (!list.length) return;
    var cur = -1;
    for (var i = 0; i < list.length; i++) {
      var t = list[i];
      if (t.kind === robotView.kind && (t.kind !== 'robot' || t.id === robotView.id)) { cur = i; break; }
    }
    var next = (cur < 0 ? 0 : (cur + dir + list.length) % list.length);
    var t2 = list[next];
    if (t2.kind === 'robot') {
      enterRobotView('robot', { id: t2.id });
      if (window.PetBridge && window.PetBridge.onPetTap) {
        try { window.PetBridge.onPetTap(t2.id); } catch (e) { /* ignore */ }
      }
    } else {
      enterRobotView(t2.kind);
    }
    toast(t2.name + ' 시점');
  }

  /** 로봇 뷰에서 앞뒤로 한 걸음(버튼) — 벽은 뚫지 않는다. */
  function rvStep(dir) {
    if (!robotView.on) return;
    var d = robotDir(robotView.yaw, 0).multiplyScalar(0.75 * dir);
    robotView.follow = false;
    rvMove(d.x, d.z);
  }

  var downAt = 0;
  var moved = 0;
  var downX = 0;
  var downY = 0;

  function canvasPoint(ev) {
    var r = canvas.getBoundingClientRect();
    return { x: (ev.clientX - r.left), y: (ev.clientY - r.top), w: r.width, h: r.height };
  }

  function pointerCount() { return Object.keys(pointers).length; }

  function twoFinger() {
    var ids = Object.keys(pointers);
    if (ids.length < 2) return null;
    var a = pointers[ids[0]];
    var b = pointers[ids[1]];
    return {
      d: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)),
      ang: Math.atan2(b.y - a.y, b.x - a.x),
      mx: (a.x + b.x) / 2,
      my: (a.y + b.y) / 2
    };
  }

  function takeControl() {
    manual = true;
    debugHold = false;
    tour = null;
    manualUntil = performance.now() + 30000;
  }

  /** 카메라 위치를 지금 값(yaw·pitch·dist·lookAt)으로 바로 맞춘다. */
  function placeCamera() {
    var cp = Math.cos(cam.pitch);
    camera.position.set(
      lookAt.x + Math.sin(cam.yaw) * cp * cam.dist,
      lookAt.y + Math.sin(cam.pitch) * cam.dist + 0.4,
      lookAt.z + Math.cos(cam.yaw) * cp * cam.dist
    );
    camera.lookAt(lookAt);
    camera.updateMatrixWorld();
  }

  var groundPlane = new T.Plane(new T.Vector3(0, 1, 0), 0);
  var gRay = new T.Raycaster();
  var gNdc = new T.Vector2();
  /** 화면 점 → 바닥(y=0) 위 점. 하늘을 가리키면 null. */
  function groundAt(px, py) {
    var w = canvas.clientWidth || 1;
    var h = canvas.clientHeight || 1;
    gNdc.set((px / w) * 2 - 1, -(py / h) * 2 + 1);
    gRay.setFromCamera(gNdc, camera);
    var out = new T.Vector3();
    var hit = gRay.ray.intersectPlane(groundPlane, out);
    if (!hit) return null;
    // 너무 먼(지평선 근처) 점은 잘라 둔다
    if (out.distanceTo(camera.position) > 400) return null;
    return out;
  }

  /** 바라보는 점을 대지(또는 집 안 방) 안으로 묶는다. */
  function clampLook() {
    if (interior.open) {
      lookAt.x = clamp(lookAt.x, ROOM.x - 3.2, ROOM.x + 3.2);
      lookAt.z = clamp(lookAt.z, ROOM.z - 2.6, ROOM.z + 2.6);
      cam.dist = clamp(cam.dist, 3.0, 16.0);
      return;
    }
    lookAt.x = clamp(lookAt.x, GX0, GX1);
    lookAt.z = clamp(lookAt.z, -GZ, GZ);
  }

  /** 두 손가락 한 번 움직임 — 손가락 가운데 아래의 바닥 점을 고정한 채 확대·회전·이동. */
  function applyGesture(prev, cur) {
    placeCamera();
    var before = groundAt(prev.mx, prev.my);
    // 확대·축소 + 회전(손가락을 시계 방향으로 돌리면 바닥도 시계 방향으로)
    cam.dist = clamp(cam.dist * (prev.d / cur.d), MIN_DIST, MAX_DIST);
    var dAng = cur.ang - prev.ang;
    if (dAng > Math.PI) dAng -= Math.PI * 2;
    if (dAng < -Math.PI) dAng += Math.PI * 2;
    cam.yaw += dAng;
    placeCamera();
    var after = groundAt(cur.mx, cur.my);
    if (before && after) {
      lookAt.x += before.x - after.x;
      lookAt.z += before.z - after.z;
    }
    clampLook();
    placeCamera();
    syncTargets();
  }

  /** 손으로 움직인 값을 목표로 삼는다(손을 떼도 튀지 않게). */
  function syncTargets() {
    cam.targetYaw = cam.yaw;
    cam.targetPitch = cam.pitch;
    cam.targetDist = cam.dist;
    lookTarget.copy(lookAt);
  }

  function onDown(ev) {
    var p = canvasPoint(ev);
    pointers[ev.pointerId] = { x: p.x, y: p.y };
    touching = true;
    var n = pointerCount();
    if (n === 1) {
      downAt = performance.now();
      downX = ev.clientX;
      downY = ev.clientY;
      moved = 0;
      gesture = null;
    } else if (n === 2) {
      gesture = twoFinger();
      moved = 999; // 두 손가락은 탭이 아니다
      syncTargets();
    }
    if (canvas.setPointerCapture) {
      try { canvas.setPointerCapture(ev.pointerId); } catch (e) { /* ignore */ }
    }
  }

  function onMove(ev) {
    if (!pointers[ev.pointerId]) return;
    var p = canvasPoint(ev);
    var prev = pointers[ev.pointerId];
    pointers[ev.pointerId] = { x: p.x, y: p.y };
    var n = pointerCount();
    if (n >= 2) {
      var cur = twoFinger();
      if (!cur) return;
      takeControl();
      if (focus) { focus = false; notifyFocus(false); }
      if (gesture) applyGesture(gesture, cur);
      gesture = cur;
      return;
    }
    var dx = p.x - prev.x;
    var dy = p.y - prev.y;
    moved += Math.abs(dx) + Math.abs(dy);
    if (robotView.on && moved > 3) {
      robotView.yaw -= dx * 0.006;
      robotView.pitch = clamp(robotView.pitch + dy * 0.006, -1.15, 1.15);
      return;
    }
    if (moved > 12) {
      takeControl();
      cam.yaw -= dx * 0.008;
      cam.pitch = clamp(cam.pitch + dy * 0.006, 0.12, 1.45);
      placeCamera();
      syncTargets();
    }
  }

  function onUp(ev) {
    var wasTap = false;
    if (pointers[ev.pointerId]) {
      delete pointers[ev.pointerId];
    }
    var n = pointerCount();
    if (n < 2) gesture = null;
    if (n === 1) {
      // 두 손가락 중 하나를 떼면 남은 손가락으로 이어서 돌리지 않게 기준만 다시 잡는다.
      moved = 999;
    }
    if (n === 0) {
      touching = false;
      var took = performance.now() - downAt;
      var dist = Math.hypot(ev.clientX - downX, ev.clientY - downY);
      wasTap = took < 650 && dist < 22 && moved < 40;
      if (wasTap) pick(ev);
    }
  }

  // 마우스 휠(미리보기·태블릿 키보드)
  canvas.addEventListener('wheel', function (ev) {
    ev.preventDefault();
    takeControl();
    var p = canvasPoint(ev);
    var g0 = { d: 100, ang: 0, mx: p.x, my: p.y };
    var g1 = { d: ev.deltaY > 0 ? 89 : 112, ang: 0, mx: p.x, my: p.y };
    applyGesture(g0, g1);
  }, { passive: false });

  var raycaster = new T.Raycaster();
  var ndc = new T.Vector2();
  function pick(ev) {
    var r = canvas.getBoundingClientRect();
    ndc.x = ((ev.clientX - r.left) / r.width) * 2 - 1;
    ndc.y = -((ev.clientY - r.top) / r.height) * 2 + 1;
    raycaster.setFromCamera(ndc, camera);
    var hits = raycaster.intersectObjects(scene.children, true);
    for (var i = 0; i < hits.length; i++) {
      var o = hits[i].object;
      while (o) {
        if (o.userData && o.userData.petId !== undefined) {
          var pid = o.userData.petId;
          if (robotView.on && robotView.kind === 'robot' && robotView.id === pid) { return; }
          selected = pid;
          playTap();
          // 1인칭 중에 다른 로봇을 탭하면 곧바로 그 로봇 눈높이로 옮겨 간다.
          if (robotView.on) enterRobotView('robot', { id: pid });
          if (window.PetBridge && window.PetBridge.onPetTap) {
            try { window.PetBridge.onPetTap(selected); } catch (e) { /* ignore */ }
          }
          return;
        }
        if (o.userData && o.userData.building) {
          if (o.userData.building === 'factory' || o.userData.building === 'bank') {
            enterRobotView(o.userData.building);
            return;
          }
          if (o.userData.building === 'district' && o.userData.houseOwner !== undefined) {
            enterRobotView('house', { owner: o.userData.houseOwner });
            return;
          }
        }
        if (o.userData && o.userData.houseOwner !== undefined && o.userData.houseOwner >= 0) {
          // 집을 콕 — 별도 방 화면 대신 1인칭으로 현관 안에 들어간다.
          enterRobotView('house', { owner: o.userData.houseOwner });
          return;
        }
        o = o.parent;
      }
    }
  }

  canvas.addEventListener('pointerdown', onDown);
  canvas.addEventListener('pointermove', onMove);
  canvas.addEventListener('pointerup', onUp);
  canvas.addEventListener('pointercancel', onUp);
  canvas.addEventListener('contextmenu', function (e) { e.preventDefault(); });

  function notifyFocus(on) {
    if (window.PetBridge && window.PetBridge.onFocus) {
      try { window.PetBridge.onFocus(!!on); } catch (e) { /* ignore */ }
    }
  }

  /** 마을 전체 시야(트랙·마을·상가가 한눈에)로 돌아간다. */
  function homeView() {
    manual = false;
    focus = false;
    debugHold = false;
    tour = null;
    cam.targetYaw = 0.0;
    cam.targetPitch = HOME_CAM.pitch;
    cam.targetDist = HOME_CAM.dist;
    lookTarget.copy(HOME_CAM.look);
  }

  /** 경기 중계 — 두 주자를, 트랙 바깥에서 비스듬히 따라간다. */
  function raceShot(race) {
    var ra = rigById[race.aId];
    var rb = rigById[race.bId];
    if (!ra || !rb) return false;
    if (race.phase === 'call') {
      lookTarget.set(TR.finish[0], 0.6, TR.finish[1]);
      cam.targetYaw = Math.PI / 2 + 0.45;   // 마을 쪽(동쪽)에서 결승선을 본다
      cam.targetPitch = 0.6;
      cam.targetDist = 24.0;
      return true;
    }
    var lead = race.leader === race.bId ? rb : ra;
    var mx = (ra.cur.x + rb.cur.x) / 2 * 0.4 + lead.cur.x * 0.6;
    var mz = (ra.cur.z + rb.cur.z) / 2 * 0.4 + lead.cur.z * 0.6;
    lookTarget.set(mx, 0.7, mz);
    var a = Math.atan2(mx - TR.cx, mz - TR.cz);   // 트랙 중심에서 주자 쪽 방위
    cam.targetYaw = a + 0.55;
    cam.targetPitch = 0.45;
    cam.targetDist = race.phase === 'done' ? 12.0 : 15.0;
    return true;
  }

  function updateCamera(dt, now) {
    if (robotView.on) {
      if (robotView.follow && robotView.kind === 'robot') {
        var fg = rigById[robotView.id];
        if (fg) {
          robotView.pos.x = fg.cur.x;
          robotView.pos.z = fg.cur.z;
          robotView.pos.y = RV_EYE;
          if (robotView.yaw === null) robotView.yaw = fg.data && fg.data.face !== undefined ? fg.data.face : 0;
        }
      }
      camera.position.copy(robotView.pos);
      if (rvLight) rvLight.position.copy(robotView.pos);
      var dir = robotDir(robotView.yaw, robotView.pitch);
      camera.lookAt(robotView.pos.x + dir.x, robotView.pos.y + dir.y, robotView.pos.z + dir.z);
      camera.updateMatrixWorld();
      return;
    }
    if (touching) {
      placeCamera();
      return;
    }
    var sel = rigById[selected];
    var racing = !!(world.race && !(world.race.phase === 'done' && world.race.t > 6));
    if (manual && now > manualUntil && !focus && !interior.open) manual = false;
    if (!debugHold) {
      if (tour && now < tour.until) {
        lookTarget.copy(tour.look);
        cam.targetYaw = tour.yaw;
        cam.targetPitch = tour.pitch;
        cam.targetDist = tour.dist;
      } else if (tour) {
        tour = null;
        if (!manual) homeView();
      } else if (interior.open) {
        // 집 안 — 손으로 자유롭게 본다(방 안으로만).
      } else if (focus && sel) {
        lookTarget.set(sel.cur.x, 0.85, sel.cur.z);
        cam.targetDist = Math.min(cam.targetDist, 4.0);
        if (!wasFocus) cam.targetDist = 3.4;
        cam.targetPitch = Math.min(cam.targetPitch, 0.55);
        if (!wasFocus && sel.data && sel.data.atHome) {
          cam.targetYaw = Math.atan2(-sel.cur.x, -sel.cur.z);
        }
      } else if (racing && !manual) {
        raceShot(world.race);
      } else if (raceViewOn && !racing && !manual) {
        homeView();
      }
      raceViewOn = racing;
      wasFocus = focus;
    }
    var follow = racing && !manual && !interior.open;
    cam.yaw = approach(cam.yaw, cam.targetYaw, follow ? 2.5 : 8, dt);
    cam.pitch = approach(cam.pitch, cam.targetPitch, 8, dt);
    cam.dist = approach(cam.dist, cam.targetDist, 6, dt);
    var lr = follow ? 3.5 : 6;
    lookAt.x = approach(lookAt.x, lookTarget.x, lr, dt);
    lookAt.y = approach(lookAt.y, lookTarget.y, lr, dt);
    lookAt.z = approach(lookAt.z, lookTarget.z, lr, dt);
    placeCamera();
  }

  // ---------------------------------------------------------------- 크기/루프
  function resize() {
    var w = stage.clientWidth || window.innerWidth;
    var h = stage.clientHeight || window.innerHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / Math.max(1, h);
    camera.updateProjectionMatrix();
  }
  window.addEventListener('resize', resize);
  window.addEventListener('orientationchange', function () { setTimeout(resize, 120); });

  var last = 0;
  var villageClock = 0;
  var paused = false;

  /** 분수 물결·회전판·집 램프 — 마을의 잔잔한 움직임. */
  function villageTick(now, dt) {
    villageClock += dt;
    var t = villageClock;
    if (fountain.userData.jet) fountain.userData.jet.scale.y = 1 + Math.sin(t * 2.4) * 0.08;
    var ripples = fountain.userData.ripples || [];
    for (var r = 0; r < ripples.length; r++) {
      var k = ((t * 0.3 + r * 0.5) % 1);
      ripples[r].scale.setScalar(0.7 + k * 1.6);
      ripples[r].material.opacity = 0.55 * (1 - k);
    }
    if (playground.userData.spin) playground.userData.spin.rotation.y = t * 0.25;
    for (var h = 0; h < houses.length; h++) {
      var ho = houses[h];
      var owner = rigById[h];
      var on = !!(owner && owner.data && owner.data.atHome);
      var target = on ? 2.6 : 0.7;
      ho.lampMat.emissiveIntensity += (target - ho.lampMat.emissiveIntensity) * Math.min(1, dt * 3);
      var pulse = on ? 0.72 + 0.28 * Math.sin(t * 1.9 + h * 1.7) : 0;
      var halo = on ? 0.26 * pulse : 0;
      ho.halo.material.opacity += (halo - ho.halo.material.opacity) * Math.min(1, dt * 3);
      ho.doorGlow.material.opacity += ((on ? 0.72 : 0.35) - ho.doorGlow.material.opacity) * Math.min(1, dt * 3);
      // 주인이 집 안에 있으면 벽·지붕을 살짝 비쳐 로봇이 보이게(그 집 1인칭 중에는 그대로).
      var camInside = false;
      if (robotView.on && ho.spec) {
        camInside = Math.hypot(robotView.pos.x - ho.spec.cx, robotView.pos.z - ho.spec.cz) < 6.0
          && Math.abs(robotView.pos.y - 1.5) < 4.0;
      }
      var ghost = on && !camInside && !(robotView.on && robotView.kind === 'house' && robotView.id === h);
      var mats = ho.wallMats || [];
      for (var mi = 0; mi < mats.length; mi++) {
        var mm = mats[mi];
        var want = ghost ? 0.22 : 1;
        if (ghost && !mm.transparent) { mm.transparent = true; mm.depthWrite = false; }
        mm.opacity += (want - mm.opacity) * Math.min(1, dt * 4);
        if (!ghost && mm.transparent && mm.opacity > 0.96) { mm.transparent = false; mm.opacity = 1; mm.depthWrite = true; }
      }
    }
  }

  /** 공장 컨베이어 위 상자가 천천히 흐른다. */
  function updateFactoryFx(now) {
    if (!factoryRig) return;
    var t = now * 0.001;
    for (var i = 0; i < factoryRig.crates.length; i++) {
      var c = factoryRig.crates[i];
      var span = 8.2;
      var pos = ((t * 0.55 + c.userData.phase) % span);
      c.position.x = FC.cx - 4.0 + pos;
    }
    for (var k = 0; k < districtHomes.length; k++) {
      var dg = districtHomes[k];
      if (dg.userData.beacon) dg.userData.beacon;
    }
  }

  function frame(now) {
    requestAnimationFrame(frame);
    var dt = last ? Math.min(0.06, (now - last) / 1000) : 0.016;
    last = now;
    if (paused) {
      renderer.render(scene, camera);
      return;
    }
    var looks = listening || now < glanceUntil;
    for (var i = 0; i < rigs.length; i++) {
      var rig = rigs[i];
      var talk = null;
      var other = null;
      for (var t = 0; t < world.talk.length; t++) {
        var ex = world.talk[t];
        if (ex.fromId === rig.id || ex.toId === rig.id) {
          talk = ex;
          var oid = ex.fromId === rig.id ? ex.toId : ex.fromId;
          var o = rigById[oid];
          if (o) other = { x: o.cur.x, z: o.cur.z };
          break;
        }
      }
      rig.update(dt, now, rig.id === selected, talk, other, looks);
      if (interior.open && rig.id === interior.owner) placeInRoom(rig, now);
      // 충전소에서 충전 중이면 번쩍번쩍
      if (rig.data && rig.data.errand && rig.data.errand.shop === 5 && rig.data.hint && rig.data.hint.indexOf('충전 중') >= 0) {
        rig.nextCharge = (rig.nextCharge === undefined ? 0.3 : rig.nextCharge) - dt;
        if (rig.nextCharge <= 0) {
          spawnEffect(rig, 'bolt', '#8fe0ff');
          rig.nextCharge = 0.7 + Math.random() * 0.5;
        }
      }
      // 집에서 쉬는 로봇 머리 위로 잠깐씩 zzz
      if (rig.data && rig.data.atHome && rig.data.homeActivity && rig.data.homeActivity.indexOf('sleep') + rig.data.homeActivity.indexOf('nap') > -2) {
        rig.nextRest = (rig.nextRest === undefined ? 1.2 : rig.nextRest) - dt;
        if (rig.nextRest <= 0) {
          spawnEffect(rig, 'zzz', '#ffe6b0');
          rig.nextRest = 2.2 + Math.random() * 1.8;
        }
      }
      // 감정 이펙트 — 가끔 머리 위로
      if (rig.data && rig.data.state) {
        rig.nextEffect -= dt;
        if (rig.nextEffect <= 0) {
          var st = rig.data.state;
          var count = Math.max(1, Math.min(3, st.face.effectCount || 1));
          var kind = st.face.effect || 'none';
          if (kind !== 'none') {
            var hex = css(st.accent);
            for (var c = 0; c < count; c++) spawnEffect(rig, kind, hex);
          }
          rig.nextEffect = 1.4 + Math.random() * 1.6;
        }
      }
    }
    updateTalkFx(dt, now);
    updateEffects(dt);
    updateCamera(dt, now);
    villageTick(now, dt);
    updateShopFx(dt, camera);
    updateDaylight(dt);
    updateSky(dt, villageClock);
    updateFactoryFx(now);
    updateConfetti(dt);
    // 듣는 중 파동
    if (listening && rigById[selected]) {
      listenRing(now);
    }
    renderer.render(scene, camera);
  }

  var nextListenRing = 0;
  function listenRing(now) {
    if (now < nextListenRing) return;
    nextListenRing = now + 900;
    var sel = rigById[selected];
    if (!sel) return;
    var ringMesh = new (function () {
      return new T.Mesh(
        new T.RingGeometry(0.3, 0.36, 32),
        new T.MeshBasicMaterial({ color: 0xffd98a, transparent: true, opacity: 0.5, side: T.DoubleSide, depthWrite: false })
      );
    })();
    ringMesh.rotation.x = -Math.PI / 2;
    ringMesh.position.set(sel.cur.x, 0.04, sel.cur.z);
    scene.add(ringMesh);
    var t0 = now;
    (function wave() {
      var k = (performance.now() - t0) / 1100;
      if (k >= 1) {
        scene.remove(ringMesh);
        ringMesh.geometry.dispose();
        ringMesh.material.dispose();
        return;
      }
      ringMesh.scale.setScalar(1 + k * 3.2);
      ringMesh.material.opacity = 0.5 * (1 - k);
      requestAnimationFrame(wave);
    })();
  }

  // ================================================================ Claude 버전 연출
  // 판단은 전부 러스트가 하고(무엇을 샀는지·집 안에서 무엇을 하는지·낮밤·이유), 여기서는 보여 주기만 한다.

  // ---------------------------------------------------------------- 화면 위 UI
  // 상단 칩(왼쪽) + 아이콘(오른쪽), 하단 슬림 바, 컴팩트 장부 카드, 관찰자 모드.
  // 3D 화면이 화면 100%를 차지하고, 이 UI 는 그 위에 얇게 얹힌다.
  var serviceOn = false;
  var observerOn = false;
  var ledgerTab = 'sum';

  (function overlayDom() {
    var st = document.createElement('style');
    st.textContent = [
      '.ov{position:absolute;z-index:8;font:600 clamp(9px,2.9vw,13px)/1.4 "Noto Sans KR",Roboto,sans-serif;color:#2e3542}',
      '#topbar{top:0;left:0;right:0;display:flex;align-items:flex-start;justify-content:space-between;',
      'padding:calc(8px + env(safe-area-inset-top)) 10px 0;pointer-events:none;gap:8px}',
      '#chip{pointer-events:auto;border:0;border-radius:999px;padding:7px 13px;background:rgba(255,255,255,0.82);',
      'color:#2e3542;font:inherit;font-weight:700;box-shadow:0 2px 8px rgba(30,50,80,0.18);backdrop-filter:blur(8px);',
      'white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:58%}',
      '#chip .dot{display:inline-block;width:7px;height:7px;border-radius:50%;background:#c8ccd6;margin-right:5px;vertical-align:1px}',
      '#chip.on .dot{background:#49c46a;box-shadow:0 0 6px #49c46a}',
      '#icons{pointer-events:auto;display:flex;gap:6px;flex-wrap:nowrap}',
      '#tops{display:flex;gap:6px;align-items:center}',
      '#icons button{width:34px;height:34px;border-radius:50%;border:0;padding:0;font-size:16px;line-height:34px;',
      'background:rgba(255,255,255,0.82);box-shadow:0 2px 8px rgba(30,50,80,0.18);backdrop-filter:blur(8px)}',
      '#icons button.on{background:rgba(255,226,150,0.95)}',
      '#bar{left:50%;transform:translateX(-50%);bottom:calc(8px + env(safe-area-inset-bottom));width:min(96%,720px);',
      'display:flex;gap:6px;align-items:center;padding:6px 8px;border-radius:999px;',
      'background:rgba(255,255,255,0.86);box-shadow:0 3px 14px rgba(30,50,80,0.2);backdrop-filter:blur(10px)}',
      '#who{flex:0 0 auto;max-width:32%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:#4a5468;font-size:0.95em}',
      '#say{flex:1 1 auto;min-width:0;border:0;background:rgba(240,244,250,0.9);border-radius:999px;padding:7px 12px;',
      'font:inherit;color:#2e3542;outline:none}',
      '#bar button{border:0;border-radius:999px;padding:7px 12px;font:inherit;font-weight:700;white-space:nowrap;',
      'background:#e7ecf5;color:#33405a}',
      '#bar button.primary{background:#4f86e8;color:#fff}',
      '#bar button.teach{background:#ffd166;color:#5a3a00}',
      '.panel{background:rgba(255,255,255,0.94);border-radius:14px;box-shadow:0 4px 18px rgba(30,50,80,0.22);padding:8px 10px;backdrop-filter:blur(10px)}',
      '#hud{position:absolute;top:56px;left:10px;z-index:7;max-width:76%;max-height:62%;overflow:auto;',
      'font:600 clamp(8px,2.7vw,12px)/1.45 "Noto Sans KR",Roboto,sans-serif;color:#2e3542}',
      '#hud .hud-head{font-size:1.06em;color:#33518a;margin-bottom:2px}',
      '#hud .row{display:flex;align-items:baseline;gap:5px}#hud .row .nm{flex:0 0 3.9em;font-weight:700;white-space:nowrap}',
      '#hud .row .mn{flex:0 0 4.4em;text-align:right;color:#1d6b45}#hud .row .dt{flex:1 1 auto;color:#5c6578;font-weight:500;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}',
      '#hud .foot{margin-top:3px;color:#5c6578;font-weight:500}',
      '#ledger{right:10px;bottom:calc(70px + env(safe-area-inset-bottom));z-index:9;width:min(88%,420px);max-height:56%;overflow:auto}',
      '#ledger .tabs{display:flex;gap:4px;margin-bottom:6px}',
      '#ledger .tabs button{flex:1;border:0;border-radius:9px;padding:5px 2px;font:inherit;background:rgba(235,240,248,0.9);color:#3a4a66}',
      '#ledger .tabs button.on{background:#4f86e8;color:#fff}',
      '#ledger h3{margin:0 0 5px;font-size:1.05em;color:#33518a}',
      '#ledger .kv{display:flex;justify-content:space-between;gap:8px;padding:2px 0;border-top:1px solid rgba(120,140,170,0.12)}',
      '#ledger .kv b{font-weight:700}#ledger .kv span{color:#1d6b45;font-weight:700}',
      '#ledger .deal{display:flex;gap:6px;border-top:1px solid rgba(120,140,170,0.12);padding:2px 0;font-weight:500}',
      '#ledger .deal .w{flex:0 0 3.1em;font-weight:700}#ledger .deal .i{flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}',
      '#ledger .deal .a{flex:0 0 4.6em;text-align:right;font-weight:700}',
      '#ledger .plus{color:#1d7a3a}#ledger .minus{color:#b0453a}',
      '#ledger .note{color:#5c6578;font-weight:500}',
      '#room{left:50%;transform:translateX(-50%);bottom:calc(70px + env(safe-area-inset-bottom));text-align:center;z-index:9}',
      '#room button{margin-left:8px;border:0;border-radius:10px;padding:4px 12px;background:#ffd166;font:inherit;color:#5a3a00}',
      '#viewbar{left:50%;transform:translateX(-50%);bottom:calc(70px + env(safe-area-inset-bottom));display:flex;gap:8px;align-items:center;z-index:10}',
      '#viewbar button{border:0;border-radius:12px;padding:8px 14px;font:inherit;font-weight:700;background:rgba(255,255,255,0.92);color:#33405a;box-shadow:0 2px 10px rgba(30,50,80,0.2)}',
      '#viewbar button.exit{background:#4f86e8;color:#fff}',
      '#viewbar .hint{background:rgba(20,30,50,0.55);color:#fff;border-radius:12px;padding:6px 10px;font-weight:600}',
      '#toast{left:50%;transform:translateX(-50%);top:22%;font-size:1.1em;transition:opacity .35s;pointer-events:none;z-index:12}',
      '#obsHint{left:50%;transform:translateX(-50%);bottom:calc(14px + env(safe-area-inset-bottom));z-index:9;',
      'background:rgba(20,30,50,0.42);color:#fff;border-radius:999px;padding:5px 14px;font-weight:600;opacity:0.55}',
      'body.observing #topbar,body.observing #bar,body.observing #ledger,body.observing #hud,',
      'body.observing #viewbar,body.observing #room{display:none!important}',
      'body.observing #obsHint{display:block!important}',
      'body.viewing #bar,body.viewing #ledger,body.viewing #hud{display:none!important}',
      '.ov[hidden]{display:none!important}'
    ].join('');
    document.head.appendChild(st);
    var html =
      '<div id="topbar" class="ov">' +
      '<button id="chip" type="button"><span class="dot"></span><span id="chip-text">러스트 펫 Claude</span></button>' +
      '<div id="tops"><div id="icons">' +
      '<button data-act="assets" title="자산">💰</button>' +
      '<button data-act="ledger" title="장부">📒</button>' +
      '<button data-act="eye" title="로봇 뷰">👁</button>' +
      '<button data-act="village" title="마을 전체">🏘</button>' +
      '<button data-act="sound" title="소리">🔊</button>' +
      '<button data-act="observer" title="관찰자 모드">🫥</button>' +
      '</div></div></div>' +
      '<div id="bar" class="ov">' +
      '<span id="who">로봇</span>' +
      '<input id="say" type="text" inputmode="text" enterkeyhint="send" placeholder="로봇들에게 말해 보세요...">' +
      '<button id="b-say" class="primary" type="button">말하기</button>' +
      '<button id="b-teach" class="teach" type="button">가르치기</button>' +
      '</div>' +
      '<div id="hud" class="ov panel" hidden><div class="hud-head" id="hud-head">💰 마을 자산</div><div id="hud-rows"></div><div class="foot" id="hud-foot"></div></div>' +
      '<div id="ledger" class="ov panel" hidden><div class="tabs">' +
      '<button data-tab="sum" type="button">요약</button><button data-tab="big" type="button">큰 거래·경기</button><button data-tab="wallet" type="button">로봇 지갑</button>' +
      '</div><div id="ledger-body"></div></div>' +
      '<div id="room" class="ov panel" hidden><span id="room-text"></span><button id="room-exit" type="button">나가기</button></div>' +
      '<div id="viewbar" class="ov" hidden><button id="view-prev" type="button" title="이전 시점">◀</button><span class="hint" id="view-hint">🕶 로봇 눈높이 · 끌어서 둘러보기</span><button id="view-next" type="button" title="다음 시점">▶</button><button id="view-up" type="button" title="앞으로">▲</button><button id="view-down" type="button" title="뒤로">▼</button><button id="view-exit" class="exit" type="button">나가기</button></div>' +
      '<div id="obsHint" class="ov" hidden>화면을 탭하면 UI 가 돌아와요</div>' +
      '<div id="toast" class="ov panel" hidden></div>';
    var wrap = document.createElement('div');
    wrap.innerHTML = html;
    while (wrap.firstChild) document.body.appendChild(wrap.firstChild);

    function on(id, fn) {
      var el = document.getElementById(id);
      if (!el) return;
      el.addEventListener('pointerdown', function (e) { e.stopPropagation(); });
      el.addEventListener('click', function (e) { e.stopPropagation(); fn(e); });
    }
    on('chip', function () {
      if (window.PetBridge && window.PetBridge.toggle24h) {
        try { window.PetBridge.toggle24h(); } catch (e) { /* ignore */ }
      } else {
        set24h(!serviceOn);
      }
    });
    document.querySelectorAll('#icons button').forEach(function (b) {
      b.addEventListener('pointerdown', function (e) { e.stopPropagation(); });
      b.addEventListener('click', function (e) {
        e.stopPropagation();
        var act = b.getAttribute('data-act');
        if (act === 'assets') setHud(!hudOn);
        else if (act === 'ledger') setLedger(!ledgerOn);
        else if (act === 'eye') { if (robotView.on) exitRobotView(); else enterRobotView('robot'); }
        else if (act === 'village') { exitRobotView(); closeInterior(); setObserver(false); homeView(); }
        else if (act === 'sound') setSound(!soundOn);
        else if (act === 'observer') setObserver(true);
      });
    });
    document.querySelectorAll('#ledger .tabs button').forEach(function (b) {
      b.addEventListener('click', function (e) {
        e.stopPropagation();
        ledgerTab = b.getAttribute('data-tab');
        renderLedger();
      });
    });
    on('b-say', function () { sendBar(); });
    on('b-teach', function () {
      if (window.PetBridge && window.PetBridge.teach) {
        try { window.PetBridge.teach(); } catch (e) { /* ignore */ }
      } else {
        toast('가르치기는 앱에서 쓸 수 있어요');
      }
    });
    var inputEl = document.getElementById('say');
    inputEl.addEventListener('keydown', function (e) {
      if (e.key === 'Enter') { e.preventDefault(); sendBar(); }
    });
    inputEl.addEventListener('pointerdown', function (e) { e.stopPropagation(); });
    on('room-exit', function () { closeInterior(); });
    on('view-exit', function () { exitRobotView(); });
    on('view-up', function () { rvStep(1); });
    on('view-down', function () { rvStep(-1); });
    on('view-prev', function () { rvCycle(-1); });
    on('view-next', function () { rvCycle(1); });
    document.getElementById('obsHint').addEventListener('click', function (e) {
      e.stopPropagation();
      setObserver(false);
    });
    // 관찰자 모드에서는 화면 아무 곳이나 탭하면 UI 가 돌아온다.
    stage.addEventListener('pointerup', function () {
      if (observerOn) setObserver(false);
    });
  })();

  /** 하단 바에서 말을 보낸다 — 앱이면 러스트 두뇌로, 미리보기면 화면에만. */
  function sendBar() {
    var el = document.getElementById('say');
    if (!el) return;
    var text = (el.value || '').trim();
    if (!text) return;
    el.value = '';
    if (window.PetBridge && window.PetBridge.say) {
      try { window.PetBridge.say(text); } catch (e) { /* ignore */ }
      reactFromBar(text);
    } else {
      toast('“' + text + '”');
    }
  }

  /** 상단 칩 — 마리 수·24시간 상태. */
  function updateChip() {
    var chip = document.getElementById('chip');
    var txt = document.getElementById('chip-text');
    if (!chip || !txt) return;
    var n = (world.pets || []).length || 15;
    txt.textContent = '러스트 펫 Claude · ' + n + '마리 · 24h ' + (serviceOn ? 'ON' : 'OFF');
    chip.classList.toggle('on', serviceOn);
  }

  function set24h(on) {
    serviceOn = !!on;
    updateChip();
    var b = document.querySelector('#icons button[data-act="observer"]');
    if (b) b.blur();
  }

  /** 관찰자 모드 — 모든 UI 를 100% 숨긴다. 화면 탭으로 돌아온다. */
  function setObserver(on) {
    observerOn = !!on;
    document.body.classList.toggle('observing', observerOn);
    var hint = document.getElementById('obsHint');
    if (hint) hint.hidden = !observerOn;
    if (window.PetBridge && window.PetBridge.observer) {
      try { window.PetBridge.observer(observerOn); } catch (e) { /* ignore */ }
    }
    var chip = document.getElementById('chip');
    if (chip) chip.blur();
  }

  /** 하단 바 왼쪽 — 선택한 로봇·보유액·집 단계. */
  function updateWho() {
    var el = document.getElementById('who');
    if (!el) return;
    var p = null;
    for (var i = 0; i < (world.pets || []).length; i++) {
      if (world.pets[i].id === selected) { p = world.pets[i]; break; }
    }
    if (!p) p = (world.pets || [])[0];
    if (!p) { el.textContent = '로봇'; return; }
    el.textContent = p.name + ' · ' + moneyText(p.money) + ' · ' + (p.houseName || '텐트');
  }

  var fullscreenOn = false;
  function setFullscreen(on) {
    fullscreenOn = !!on;
    var b = document.getElementById('t-full');
    if (b) {
      b.classList.toggle('on', fullscreenOn);
      b.textContent = fullscreenOn ? '↙' : '⛶';
    }
    setTimeout(resize, 60);
    setTimeout(resize, 400);
  }

  var toastTimer = 0;
  function toast(text, ms) {
    var el = document.getElementById('toast');
    if (!el) return;
    el.textContent = text;
    el.hidden = false;
    el.style.opacity = '1';
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () {
      el.style.opacity = '0';
      setTimeout(function () { el.hidden = true; }, 420);
    }, ms || 2600);
  }

  // ---------------------------------------------------------------- 시계 · 낮과 밤
  // 로봇 마을에는 밤이 없다 — 하늘색만 아침·낮·노을·저녁으로 바뀐다(러스트가 시각으로 정한다).
  var daylightCur = 1;
  var daylightTarget = 1;
  // 파란 하늘 — 아침·낮·노을·저녁에 따라 살짝만 색이 바뀐다(캄캄해지지 않는다).
  var SKY = {
    morning: { top: 0x5ba0e8, mid: 0xc2e4ff, low: 0xf4fbff, fog: 0xcfe9ff, key: 0xfff0dc },
    day: { top: 0x3f8ce0, mid: 0x9fd0ff, low: 0xe8f6ff, fog: 0xc8e8ff, key: 0xfff6e2 },
    sunset: { top: 0x6d86c9, mid: 0xf0b492, low: 0xffe6cc, fog: 0xecd0b8, key: 0xffd0a0 },
    evening: { top: 0x44548a, mid: 0x7c92c2, low: 0xc6d8ec, fog: 0xa8bcd6, key: 0xcdd8ff }
  };
  var skyName = 'day';
  var skyBg = new T.Color(SKY.day.fog);
  var skyFog = new T.Color(SKY.day.fog);
  var skyKey = new T.Color(SKY.day.key);
  var topC = new T.Color(SKY.day.top);
  var midC = new T.Color(SKY.day.mid);
  var lowC = new T.Color(SKY.day.low);
  var base = { hemi: hemi.intensity, key: key.intensity, fill: fill.intensity, warm: warm.intensity };
  var skyPaintAt = 0;

  function renderClock(t) {
    if (!t) return;
    daylightTarget = clamp(t.daylight, 0.55, 1);
    if (t.sky && SKY[t.sky]) skyName = t.sky;
  }

  function updateDaylight(dt) {
    daylightCur = approach(daylightCur, daylightTarget, 0.8, dt);
    var d = daylightCur;
    var sk = SKY[skyName];
    var k = Math.min(1, dt * 0.8);
    topC.lerp(new T.Color(sk.top), k);
    midC.lerp(new T.Color(sk.mid), k);
    lowC.lerp(new T.Color(sk.low), k);
    skyFog.lerp(new T.Color(sk.fog), k);
    skyKey.lerp(new T.Color(sk.key), k);
    BG.copy(skyFog);
    scene.fog.color.copy(skyFog);
    key.color.copy(skyKey);
    hemi.intensity = base.hemi * (0.6 + 0.4 * d);
    key.intensity = base.key * (0.55 + 0.45 * d);
    fill.intensity = base.fill * (0.7 + 0.3 * d);
    warm.intensity = base.warm * d;
    // 하늘 캔버스는 초당 몇 번만 다시 그린다(매 프레임 업로드 방지).
    var now = performance.now();
    if (now - skyPaintAt > 260) {
      skyPaintAt = now;
      paintSky({ top: topC, mid: midC, low: lowC });
    }
    // 저녁에는 가로등이 은은하게 켜진다
    var dusk = clamp((1 - d) / 0.45, 0, 1);
    for (var i = 0; i < lamps.length; i++) {
      var gl = lamps[i].userData.globe;
      if (gl) gl.material.emissiveIntensity = 0.35 + 1.6 * dusk;
    }
  }

  // ---------------------------------------------------------------- 컴팩트 장부 카드 (요약 · 큰 거래/경기 · 로봇 지갑)
  var ledgerOn = false;
  function setLedger(on) {
    ledgerOn = !!on;
    var el = document.getElementById('ledger');
    if (el) el.hidden = !ledgerOn;
    if (ledgerOn && hudOn) setHud(false);
    renderLedger();
  }

  function signed(n) {
    return (n > 0 ? '+' : (n < 0 ? '-' : '')) + moneyText(Math.abs(n));
  }

  var DEAL_LABEL = {
    buy: '구매', race: '내기', cheer: '응원', job: '알바', support: '지원금',
    factory: '공장 몫', dividend: '배당', deposit: '예금', interest: '이자', loan: '대출'
  };

  function renderLedger() {
    if (!ledgerOn) return;
    var el = document.getElementById('ledger');
    if (!el) return;
    var body = document.getElementById('ledger-body');
    var tabs = el.querySelectorAll('.tabs button');
    for (var t = 0; t < tabs.length; t++) {
      tabs[t].classList.toggle('on', tabs[t].getAttribute('data-tab') === ledgerTab);
    }
    var pets = world.pets || [];
    var shops = world.shops || [];
    var total = 0;
    shops.forEach(function (sp) { total += sp.revenue || 0; });
    total = Math.max(total, (world.shop && world.shop.revenue) || 0);
    var fac = world.factory || { vault: 0, dividends: 0, merchant: 0 };
    var bank = world.bank || { capital: 0, deposits: 0, loans: 0, interest: 0 };
    var html = '';

    if (ledgerTab === 'sum') {
      html += '<h3>📒 마을 살림 요약</h3>';
      html += '<div class="kv"><b>마을 자산</b><span>' + escHtml(moneyText(world.totalWorth || 0)) + '</span></div>';
      html += '<div class="kv"><b>상가 6곳 매출</b><span>' + escHtml(moneyText(total)) + '</span></div>';
      html += '<div class="kv"><b>상인 수수료(18%)</b><span>' + escHtml(moneyText(fac.merchant || 0)) + '</span></div>';
      html += '<div class="kv"><b>협동조합 금고</b><span>' + escHtml(moneyText(fac.vault || 0)) + '</span></div>';
      html += '<div class="kv"><b>지금까지 배당</b><span>' + escHtml(moneyText(fac.dividends || 0)) + '</span></div>';
      html += '<div class="kv"><b>은행 자본</b><span>' + escHtml(moneyText(bank.capital || 0)) + '</span></div>';
      html += '<div class="kv"><b>예금 / 대출</b><span>' + escHtml(moneyText(bank.deposits || 0)) + ' / ' + escHtml(moneyText(bank.loans || 0)) + '</span></div>';
      html += '<div class="kv"><b>트랙 경기</b><span>' + (world.racesRun || 0) + '회</span></div>';
      html += '<div class="kv"><b>마을 돈 합계</b><span>' + escHtml(moneyText(world.totalMoney || 0)) + '</span></div>';
      html += '<div class="note">' + escHtml(world.summary || '') + '</div>';
    } else if (ledgerTab === 'big') {
      html += '<h3>💥 큰 거래 · 경기</h3>';
      var r = world.race;
      if (r) {
        html += '<div class="note">🏁 ' + escHtml(r.aName + ' vs ' + r.bName) + ' · 판돈 ' + escHtml(moneyText(r.stake)) +
          ' · ' + escHtml(r.phase === 'done' ? r.note : (r.phase === 'run' ? '달리는 중' : '출발 준비')) + '</div>';
      }
      var big = (world.deals || []).filter(function (d) {
        return Math.abs(d.amount) >= 300000 || d.kind === 'race' || d.kind === 'dividend' ||
          d.kind === 'loan' || d.kind === 'factory' || d.kind === 'interest';
      }).slice(0, 24);
      big.forEach(function (d) {
        var what = (DEAL_LABEL[d.kind] || d.kind) + ' · ' + (d.shopName ? d.shopName + ' · ' : '') + d.item;
        html += '<div class="deal"><span class="w">' + escHtml(d.whoName) + '</span><span class="i">' + escHtml(what) +
          '</span><span class="a ' + (d.amount >= 0 ? 'plus' : 'minus') + '">' + escHtml(signed(d.amount)) + '</span></div>';
      });
      if (!big.length) html += '<div class="note">아직 큰 거래가 없어요</div>';
    } else {
      html += '<h3>👛 로봇 지갑</h3>';
      var sorted = pets.slice().sort(function (a, b) { return (b.worth || 0) - (a.worth || 0); });
      sorted.forEach(function (p) {
        var badge = p.role === 'referee' ? '심판 ' : (p.role === 'merchant' ? '상인 ' : (p.role === 'banker' ? '은행장 ' : ''));
        var extra = (p.deposit ? ' · 예금 ' + moneyText(p.deposit) : '') + (p.loan ? ' · 빚 ' + moneyText(p.loan) : '');
        html += '<div class="deal"><span class="w">' + escHtml(badge + p.name) + '</span><span class="i">' +
          escHtml((p.houseName || '텐트') + ' · ' + (p.gearName || '없음') + extra) +
          '</span><span class="a plus">' + escHtml(moneyText(p.money)) + '</span></div>';
      });
    }
    if (body) body.innerHTML = html;
  }

  // 새 거래 — 집을 샀으면 그 집으로 카메라가 날아가 축하한다.
  var lastDealSeq = -1;
  function syncDeals(deals) {
    if (!deals.length) return;
    var newest = deals[0].seq;
    if (lastDealSeq < 0) { lastDealSeq = newest; return; } // 처음 받은 장부는 지나간 일
    var fresh = deals.filter(function (d) { return d.seq > lastDealSeq; }).reverse();
    lastDealSeq = Math.max(lastDealSeq, newest);
    fresh.forEach(function (d) {
      if (d.kind !== 'buy') return;
      var rig = rigById[d.who];
      if (d.shop === 1) {
        celebrateHouse(d.who, d.item);
      } else if (d.shop === 0 || d.shop === 2) {
        if (rig) rig.say(d.item + ' 샀다!', 2200);
        toast('🛍 ' + d.whoName + '가 ' + d.shopName + '에서 ' + d.item + ' (' + moneyText(-d.amount) + ')', 2400);
      } else if (rig) {
        rig.say(d.shop === 3 ? '냠냠 ' + d.item : d.item + ' 한 잔', 1800);
      }
    });
  }

  // ---------------------------------------------------------------- 집 완공 축하
  var confetti = [];
  function burstConfetti(x, y, z) {
    var colors = [0xff9d8a, 0xffd166, 0x8fd6b4, 0x9fc2f2, 0xc7a9ef];
    for (var i = 0; i < 60; i++) {
      var m = new T.Mesh(boxGeo(0.08, 0.02, 0.05), new T.MeshBasicMaterial({ color: colors[i % colors.length], transparent: true }));
      m.position.set(x, y, z);
      var a = Math.random() * Math.PI * 2;
      var sp = 1.2 + Math.random() * 2.2;
      confetti.push({ m: m, vx: Math.cos(a) * sp, vy: 3 + Math.random() * 3, vz: Math.sin(a) * sp, life: 0, spin: Math.random() * 8 });
      scene.add(m);
    }
  }
  function updateConfetti(dt) {
    for (var i = confetti.length - 1; i >= 0; i--) {
      var c = confetti[i];
      c.life += dt;
      c.vy -= 6.5 * dt;
      c.m.position.x += c.vx * dt;
      c.m.position.y = Math.max(0.03, c.m.position.y + c.vy * dt);
      c.m.position.z += c.vz * dt;
      c.m.rotation.x += c.spin * dt;
      c.m.rotation.z += c.spin * 0.7 * dt;
      c.m.material.opacity = clamp(3.2 - c.life, 0, 1);
      if (c.life > 3.2) {
        scene.remove(c.m);
        c.m.material.dispose();
        confetti.splice(i, 1);
      }
    }
  }
  function celebrateHouse(owner, name) {
    var hs = L.houses[owner];
    if (!hs) return;
    var rig = rigById[owner];
    var who = rig && rig.data ? rig.data.name : '';
    toast('🎉 ' + who + '의 집이 ' + name + '(으)로 바뀌었어요!', 3400);
    burstConfetti(hs.pos[0], 2.4, hs.pos[1]);
    if (rig) rig.say(name + ' 완공!', 3000);
    if (!manual && !focus && !interior.open && !(world.race && world.race.phase === 'run')) {
      tour = {
        until: performance.now() + 4600,
        look: new T.Vector3(hs.pos[0], 1.0, hs.pos[1]),
        yaw: hs.angle + Math.PI + 0.35,  // 마을 쪽에서 집 정면을 본다
        pitch: 0.45,
        dist: 8.5
      };
    }
  }

  // ---------------------------------------------------------------- 경기 중계 막대
  function renderRaceBar() {
    var el = document.getElementById('racebar');
    if (!el) return;
    var r = world.race;
    if (!r || ledgerOn) { el.hidden = true; return; }
    el.hidden = false;
    var ra = rigById[r.aId];
    var rb = rigById[r.bId];
    function lane(name, p, rig, lead) {
      var col = rig && rig.data ? css(rig.data.color) : '#e08a72';
      return '<div class="lane"><b>' + (lead ? '🥇' : '') + escHtml(name) + '</b><div class="bar"><i style="width:' +
        Math.round(clamp(p, 0, 1) * 100) + '%;background:' + col + '"></i></div><span>' + Math.round(clamp(p, 0, 1) * 100) + '%</span></div>';
    }
    var head = r.phase === 'call' ? '출발선으로 가는 중' : (r.phase === 'run' ? (r.gap ? Math.round(r.gap) + 'm 차이' : '접전') : '결승!');
    var extra = (r.leadChanges ? ' · 역전 ' + r.leadChanges + '번' : '') + ((r.bets && r.bets.length) ? ' · 응원 ' + r.bets.length : '');
    el.innerHTML = '<div class="rt"><span>🏁 ' + escHtml(r.aName + ' vs ' + r.bName) + ' · 판돈 ' + escHtml(moneyText(r.stake)) +
      '</span><span>' + escHtml(head + extra) + '</span></div>' +
      lane(r.aName, r.progressA, ra, r.phase !== 'call' && r.leader === r.aId) +
      lane(r.bName, r.progressB, rb, r.phase !== 'call' && r.leader === r.bId) +
      (r.phase === 'done' ? '<div class="rt"><span>' + escHtml(r.note) + '</span></div>' : '');
  }

  // ---------------------------------------------------------------- 왜 이 표정이야?
  var whyKey = '';
  var whyTimer = 0;
  function renderWhy(h) {
    var el = document.getElementById('why');
    if (!el || !h) return;
    var key = h.text + '|' + (h.recalled ? h.recalled.text : '');
    if (key === whyKey) return;
    var first = whyKey === '';
    whyKey = key;
    if (first) return; // 앱을 켜자마자 지난 말을 다시 띄우지 않는다
    var html = '<div class="q">“' + escHtml(h.text) + '” — 왜 이 표정이냐면</div>';
    if (h.recalled) {
      html += '<div>🧠 배운 말 “' + escHtml(h.recalled.text) + '”이 떠올랐어요 (닮은 정도 ' + Math.round(h.recalled.similarity * 100) + '%)</div>';
    }
    if (h.cues && h.cues.length) {
      html += '<div>';
      h.cues.forEach(function (c) {
        html += '<span class="cue' + (c.negated ? ' neg' : '') + '">' + escHtml(c.word) + ' → ' + escHtml(c.emotion) + (c.negated ? ' (부정)' : '') + '</span>';
      });
      html += '</div>';
    } else if (!h.recalled) {
      html += '<div>감정 단어가 없어서 말투로 짐작했어요</div>';
    }
    if (h.top && h.top.length) {
      html += '<div class="q">' + h.top.map(function (t) { return escHtml(t.emotion) + ' ' + Math.round(t.p * 100) + '%'; }).join(' · ') + '</div>';
    }
    el.innerHTML = html;
    el.hidden = false;
    clearTimeout(whyTimer);
    whyTimer = setTimeout(function () { el.hidden = true; }, 9000);
  }

  // ---------------------------------------------------------------- 집 안
  // 마을 밖(멀리 떨어진 곳)에 방 하나를 지어 두고, 집을 열면 카메라가 그 방으로 간다.
  // 방 크기·가구는 집 단계와 가진 가구(러스트 wallet), 로봇의 자리·자세는 러스트가 정한 '집 안 활동'을 따른다.
  var ROOM = new T.Vector3(320, 0, 0);
  var interior = { open: false, owner: -1, group: null, key: '', look: new T.Vector3(320, 0.9, 0) };
  var ROOM_SPOT = {
    sleep: [-2.25, 0.52, -1.2, 0], nap: [2.6, 0, -1.9, -2.4], charge: [1.0, 0, 0.6, 0], cook: [-2.3, 0, 0.6, -Math.PI / 2],
    books: [0.2, 0, -1.4, Math.PI], tv: [1.9, 0, 0.7, Math.PI], piano: [2.55, 0, 0.55, 0.0],
    plants: [2.4, 0, -1.6, 2.4], garden: [-1.3, 0, -1.7, Math.PI], rest: [-1.3, 0, -1.6, Math.PI],
    sofa: [0.9, 0, 0.9, Math.PI], lamp: [-0.6, 0, 1.1, 0.3], aquarium: [-2.9, 0, -2.2, Math.PI / 2],
    telescope: [2.7, 0, -2.2, 2.6], console: [2.2, 0, 1.9, Math.PI], art: [-1.6, 0, 1.6, 0.6]
  };

  function buildRoom(p) {
    var g = new T.Group();
    g.position.copy(ROOM);
    var tier = p.house || 1;
    var walls10 = [0xe8dcc6, 0xf5e6cf, 0xe8f0f8, 0xeaf5e4, 0xf8ecf4, 0xf2ead2, 0xe4f0e6, 0xf6e6d8, 0xf1e2c6, 0xeaf4ff];
    var floors10 = [0xb99b74, 0xc9a27a, 0xd7b48c, 0xc8a986, 0xb98f6a, 0xd2b58a, 0xc6b49a, 0xc9a27a, 0xb98f6a, 0xbfcdd8];
    var wallCol = walls10[Math.min(10, Math.max(1, tier)) - 1];
    var floorCol = floors10[Math.min(10, Math.max(1, tier)) - 1];
    // 바닥 · 벽 두 면(카메라 쪽은 열어 둔다)
    box(g, 7.2, 0.12, 5.8, floorCol, 0, -0.06, 0, { rough: 0.85 });
    box(g, 7.2, 3.0, 0.14, wallCol, 0, 1.5, -2.9, { rough: 0.9 });
    box(g, 0.14, 3.0, 5.8, wallCol, -3.6, 1.5, 0, { rough: 0.9 });
    box(g, 7.2, 0.14, 0.18, 0xb98a5a, 0, 0.07, -2.82, {});
    // 창문 — 밖은 지금 하늘색(낮/밤)
    var sky = new T.Color(0x232846).lerp(new T.Color(0xbfe4ff), daylightTarget);
    box(g, 1.5, 1.1, 0.06, 0x8a6a4a, -1.3, 1.75, -2.84, {});
    var pane = new T.Mesh(new T.PlaneGeometry(1.3, 0.92), new T.MeshBasicMaterial({ color: sky }));
    pane.position.set(-1.3, 1.75, -2.8);
    g.add(pane);
    if (tier >= 3) {
      // 정원집부터 창밖에 텃밭이 보인다
      for (var k = 0; k < 5; k++) sph(g, 0.09, 0x74bd5c, -1.85 + k * 0.28, 1.36, -2.78, {});
    }
    // 러그
    var rug = new T.Mesh(new T.CircleGeometry(1.4, 40), mat(new T.Color(css(p.color)).lerp(new T.Color(0xffffff), 0.45), { rough: 1 }));
    rug.rotation.x = -Math.PI / 2;
    rug.position.set(0.8, 0.01, 0.2);
    g.add(rug);
    var has = {};
    (p.furniture || []).forEach(function (f) { has[f] = true; });
    if (has.bed) {
      rbox(g, 1.5, 0.4, 2.1, 0.06, 0xb98a5a, -2.4, 0.2, -1.6, {});
      rbox(g, 1.4, 0.16, 1.9, 0.06, 0xfff8ec, -2.4, 0.46, -1.55, {});
      rbox(g, 1.42, 0.12, 1.1, 0.05, css(p.color), -2.4, 0.56, -1.1, {});
      rbox(g, 0.7, 0.14, 0.4, 0.06, 0xffffff, -2.4, 0.6, -2.35, {});
    }
    if (has.plants) {
      [[3.0, -2.35], [-3.15, 2.3], [0.9, -2.45]].forEach(function (q) {
        cyl(g, 0.2, 0.15, 0.34, 0xd9b28a, q[0], 0.17, q[1], {});
        var leaf = new T.Mesh(new T.IcosahedronGeometry(0.32, 0), mat(0x6fb85f, { flat: true }));
        leaf.position.set(q[0], 0.58, q[1]);
        g.add(leaf);
      });
    }
    if (has.books) {
      box(g, 1.5, 2.0, 0.42, 0xa97745, 0.2, 1.0, -2.6, {});
      for (var sh = 0; sh < 4; sh++) {
        for (var bk = 0; bk < 7; bk++) {
          box(g, 0.13, 0.34, 0.28, [0xe08a72, 0x7fb8f0, 0xffd166, 0x86d3b0, 0xc7a9ef][(sh + bk) % 5],
            -0.3 + bk * 0.17, 0.3 + sh * 0.45, -2.5, {});
        }
      }
    }
    if (has.kitchen) {
      box(g, 0.7, 0.9, 1.9, 0xfff3e0, -3.15, 0.45, 0.6, {});
      box(g, 0.74, 0.06, 1.94, 0x8a7a6a, -3.15, 0.92, 0.6, {});
      cyl(g, 0.16, 0.14, 0.14, 0x5a5266, -3.05, 1.02, 0.3, { metal: 0.6 });
      sph(g, 0.08, 0xff6b5a, -3.1, 1.0, 1.1, {});
    }
    if (has.tv) {
      box(g, 1.6, 0.4, 0.45, 0x6b5a49, 1.9, 0.2, -2.55, {});
      box(g, 1.5, 0.86, 0.08, 0x2a2732, 1.9, 1.05, -2.62, { metal: 0.3, rough: 0.3 });
      var screen = new T.Mesh(new T.PlaneGeometry(1.36, 0.74), new T.MeshBasicMaterial({ color: 0x8fd0ff }));
      screen.position.set(1.9, 1.05, -2.57);
      g.add(screen);
      g.userData.tvScreen = screen;
    }
    if (has.piano) {
      rbox(g, 1.4, 1.0, 0.55, 0.04, 0x2e2634, 2.55, 0.5, 1.55, { rough: 0.3, metal: 0.2 });
      box(g, 1.3, 0.04, 0.3, 0xfffdf6, 2.55, 0.78, 1.18, {});
      box(g, 0.8, 0.42, 0.36, 0x6b5a49, 2.55, 0.21, 0.75, {});
    }
    // 집 단계 표시
    var plate = new T.Mesh(new T.PlaneGeometry(2.6, 0.5), new T.MeshBasicMaterial({
      map: textTexture(p.name + '의 ' + (p.houseName || '오두막'), { w: 640, h: 128, size: 60, bg: 'rgba(255,248,236,0.95)', color: '#5a3a2a' }),
      transparent: true
    }));
    plate.position.set(2.2, 2.4, -2.8);
    g.add(plate);
    // 은은한 방 조명
    var lamp = new T.PointLight(0xffe2b0, 0.35, 10);
    lamp.position.set(0.5, 2.7, 0.5);
    g.add(lamp);
    scene.add(g);
    return g;
  }

  function roomKey(p) {
    return [p.house, (p.furniture || []).join(','), p.homeActivity].join('|');
  }

  function refreshInterior() {
    var rig = rigById[interior.owner];
    if (!rig || !rig.data) return;
    var p = rig.data;
    var key = roomKey(p);
    if (key !== interior.key) {
      if (interior.group) {
        scene.remove(interior.group);
        disposeTree(interior.group);
      }
      interior.group = buildRoom(p);
      interior.key = key;
    }
    var label = p.atHome ? p.homeActivityLabel : '집으로 오는 중이에요…';
    var room = (p.furniture || []).length + '/' + (p.room || 2) + ' 가구';
    var t = document.getElementById('room-text');
    if (t) t.textContent = '🏠 ' + p.name + ' · ' + label + ' · ' + room;
  }

  function openInterior(owner) {
    var rig = rigById[owner];
    if (!rig || !rig.data || rig.data.role !== 'villager') {
      // 심판·상인은 집이 없다 — 첫 번째 마을 로봇의 집으로
      rig = rigById[0];
      owner = 0;
      if (!rig) return;
    }
    // 러스트에게 알린다 — 주인이 집으로 와서 무엇을 하는지 보여 준다.
    if (window.PetBridge && window.PetBridge.visitHouse) {
      try { window.PetBridge.visitHouse(owner); } catch (e) { /* ignore */ }
    }
    interior.open = true;
    interior.owner = owner;
    interior.key = '';
    refreshInterior();
    focus = false;
    manual = true;
    manualUntil = Infinity;
    debugHold = false;
    tour = null;
    cam.targetYaw = 0.72;
    cam.targetPitch = 0.6;
    cam.targetDist = 9.5;
    // 카메라를 방으로 바로 옮긴다(마을 위를 날아가지 않게).
    lookAt.copy(interior.look);
    lookTarget.copy(interior.look);
    cam.yaw = cam.targetYaw;
    cam.pitch = cam.targetPitch;
    cam.dist = cam.targetDist;
    var roomEl = document.getElementById('room');
    if (roomEl) roomEl.hidden = false;
  }

  function closeInterior() {
    if (!interior.open) return;
    interior.open = false;
    var roomEl = document.getElementById('room');
    if (roomEl) roomEl.hidden = true;
    var rig = rigById[interior.owner];
    if (rig) {
      lookAt.set(rig.cur.x, 0.8, rig.cur.z);
      lookTarget.set(rig.cur.x, 0.8, rig.cur.z);
      cam.dist = cam.targetDist = 12;
      manual = true;
      manualUntil = performance.now() + 15000;
    } else {
      homeView();
    }
  }

  /** 집 안 활동에 맞춰 로봇을 방 안 자리에 둔다(마을의 실제 위치는 그대로). */
  function placeInRoom(rig, now) {
    var p = rig.data;
    if (!p || !p.atHome) {
      rig.group.visible = true;
      return;
    }
    var spot = ROOM_SPOT[p.homeActivity] || ROOM_SPOT.rest;
    var bob = p.homeActivity === 'sleep' || p.homeActivity === 'nap' ? Math.sin(now * 0.0015) * 0.01 : Math.abs(Math.sin(now * 0.004)) * 0.03;
    rig.group.position.set(ROOM.x + spot[0], ROOM.y + spot[1] + bob, ROOM.z + spot[2]);
    rig.group.rotation.y = spot[3];
    if (p.homeActivity === 'sleep' || p.homeActivity === 'nap') {
      if (Math.random() < 0.012) spawnEffect(rig, 'zzz', '#ffe6b0');
    } else if (p.homeActivity === 'piano' || p.homeActivity === 'tv') {
      if (Math.random() < 0.01) spawnEffect(rig, 'note', '#ffd27a');
    }
    if (interior.group && interior.group.userData.tvScreen) {
      var c = 0.6 + 0.4 * Math.sin(now * 0.003);
      interior.group.userData.tvScreen.material.color.setRGB(0.5 * c, 0.75 * c + 0.1, 1.0);
    }
  }

  // ---------------------------------------------------------------- 바깥 API
  var chromeLine = '';

  /** 하단 바 입력(음성 결과 포함)으로 들어온 말 — 화면에서도 반응을 보여 준다. */
  function reactFromBar(text) {
    for (var i = 0; i < rigs.length; i++) {
      if (rigs[i].id === selected) {
        rigs[i].say(text, 2400);
        break;
      }
    }
    glanceUntil = performance.now() + 1500;
    playChirp();
  }

  function bridgeReady() {
    if (window.PetBridge && window.PetBridge.onReady) {
      try { window.PetBridge.onReady(); } catch (e) { /* ignore */ }
    }
  }

  window.RustPet = {
    setWorld: function (obj, animate) { applyWorld(obj, animate); },
    setWorldJson: function (text, animate) {
      try { applyWorld(JSON.parse(text), animate); } catch (e) { /* bad json */ }
    },
    setFocus: function (v) { focus = !!v; debugHold = false; },
    pause: function (v) { paused = !!v; },
    setListening: function (v) {
      listening = !!v;
      if (listening) {
        glanceUntil = performance.now() + 1500;
        playListen();
      }
    },
    glance: function () {
      glanceUntil = performance.now() + 1600;
      playChirp();
    },
    setSound: function (v) { setSound(v); },
    setFullscreen: function (v) { setFullscreen(v); },
    setLedger: function (v) { setLedger(v); },
    // ---- v1.4.2 UI
    set24h: function (v) { set24h(!!v); },
    setChrome: function (s) {
      // 마을 요약은 툴팁으로만 — 하단 바 왼쪽은 선택한 로봇 정보를 지킨다.
      var el = document.getElementById('who');
      if (el) el.title = String(s || '');
      chromeLine = String(s || '');
    },
    toast: function (text) { toast(String(text), 3000); },
    heardText: function (text) {
      var el = document.getElementById('say');
      if (el) el.value = String(text || '');
      reactFromBar(String(text || ''));
    },
    partialText: function (text) {
      var el = document.getElementById('say');
      if (el) el.value = String(text || '');
    },
    setMicState: function (on) {
      var b = document.getElementById('b-say');
      if (!b) return;
      b.textContent = on ? '듣는 중…' : '말하기';
      b.classList.toggle('primary', !on);
    },
    setObserver: function (v) { setObserver(!!v); },
    enterFactory: function () { enterRobotView('factory'); },
    enterBank: function () { enterRobotView('bank'); },
    enterRobot: function () { enterRobotView('robot'); },
    exitView: function () { exitRobotView(); },
    robotView: function () { return robotView.on; },
    back: function () {
      if (observerOn) { setObserver(false); return; }
      if (robotView.on) { exitRobotView(); return; }
      if (interior.open) { closeInterior(); return; }
      if (ledgerOn) { setLedger(false); return; }
      if (hudOn) { setHud(false); return; }
      if (window.PetBridge && window.PetBridge.exitApp) {
        try { window.PetBridge.exitApp(); } catch (e) { /* ignore */ }
        return;
      }
      homeView();
    },
    openHouse: function (i) { enterRobotView('house', { owner: i | 0 }); },
    cycleView: function (d) { rvCycle(d || 1); },
    closeHouse: function () { closeInterior(); },
    home: function () { closeInterior(); homeView(); },
    setSilent: function () { setSound(false); },
    // 자산 패널(마을 12마리의 보유 금액·집 단계·장비·전적)
    setHud: function (v) { setHud(v); },
    isHud: function () { return hudOn; },
    // 머리 위 이름·금액 표
    setLabels: function (v) {
      labelsOn = !!v;
      for (var i = 0; i < rigs.length; i++) rigs[i].label.visible = labelsOn;
    },
    // 시선을 트랙(경기)·상점으로 옮겨 본다.
    lookTrack: function () {
      focus = false; debugHold = false; manual = true; manualUntil = performance.now() + 30000;
      cam.targetYaw = 0.0; cam.targetPitch = 0.75; cam.targetDist = 52.0; lookTarget.set(TR.cx, 0.6, TR.cz);
    },
    lookShop: function () {
      focus = false; debugHold = false; manual = true; manualUntil = performance.now() + 30000;
      cam.targetYaw = -Math.PI / 2 + 0.3; cam.targetPitch = 0.5; cam.targetDist = 20.0; lookTarget.set(ST.x0 + 2.5, 0.8, 0);
    },
    // 검증용: 두 손가락 제스처를 한 번 적용한다(화면 픽셀).
    gesture: function (a, b) { takeControl(); applyGesture(a, b); },
    project: function (x, z) {
      placeCamera();
      var v = new T.Vector3(x, 0, z).project(camera);
      return [(v.x + 1) / 2 * canvas.clientWidth, (1 - v.y) / 2 * canvas.clientHeight];
    },
    lookVillage: function () { closeInterior(); homeView(); },
    // 말풍선(검증용)
    say: function (id, text, ms) {
      var rig = rigById[id | 0];
      if (rig) rig.say(text, ms || 2400);
    },
    select: function (i) {
      selected = i | 0;
      var sel = rigById[selected];
      if (sel) {
        var a = sel.data.state.accent || [255, 220, 150];
        glowLight.color.setRGB(a[0] / 255, a[1] / 255, a[2] / 255);
      }
    },
    isReady: function () { return true; },
    // 검증용(개발): 카메라를 직접 옮겨 한 마리를 크게 본다.
    debugCam: function (yaw, pitch, dist, tx, ty, tz) {
      cam.targetYaw = cam.yaw = yaw;
      cam.targetPitch = cam.pitch = pitch;
      cam.targetDist = cam.dist = dist;
      lookAt.set(tx, ty, tz);
      lookTarget.set(tx, ty, tz);
      focus = false;
      debugHold = true;
    },
    info: function () {
      var home = 0;
      for (var i = 0; i < rigs.length; i++) if (rigs[i].data && rigs[i].data.atHome) home++;
      return {
        pets: rigs.length,
        houses: houses.length,
        atHome: home,
        hud: hudOn,
        labels: labelsOn,
        race: world.race ? {
          seq: world.race.seq, phase: world.race.phase,
          a: world.race.aName, b: world.race.bName,
          pa: Math.round(world.race.progressA * 100),
          pb: Math.round(world.race.progressB * 100),
          bets: world.race.bets ? world.race.bets.length : 0
        } : null,
        shop: world.shop || null,
        racesRun: world.racesRun || 0,
        totalWorth: world.totalWorth || 0,
        money: (world.pets || []).map(function (p) { return [p.name, p.money, p.house, p.gear]; }),
        talks: world.talk.length,
        selected: selected,
        factory: world.factory || null,
        bank: world.bank || null,
        houseTiers: houses.map(function (h) { return h.tier; }),
        district: districtHomes.length,
        robotView: robotView.on,
        observer: observerOn,
        ledger: ledgerOn,
        ledgerTab: ledgerTab,
        sound: soundOn,
        radius: WORLD_R,
        focus: focus,
        camDist: Math.round(cam.dist * 10) / 10,
        look: [Math.round(lookAt.x * 10) / 10, Math.round(lookAt.z * 10) / 10],
        at: rigs.map(function (r) {
          return [r.id, Math.round(r.cur.x * 10) / 10, Math.round(r.cur.z * 10) / 10,
            r.data && r.data.atHome ? 1 : 0];
        }),
        calls: renderer.info.render.calls,
        triangles: renderer.info.render.triangles,
        fx: (function () {
          var out = [];
          for (var k in talkFx) {
            var f = talkFx[k];
            out.push({
              seq: f.seq,
              orb: [Math.round(f.outOrb.position.x * 10) / 10, Math.round(f.outOrb.position.y * 10) / 10,
                Math.round(f.outOrb.position.z * 10) / 10],
              ov: f.outOrb.visible, iv: f.inOrb.visible,
              oo: Math.round(f.outOrb.material.opacity * 100) / 100,
              sos: Math.round(f.sSprite.material.opacity * 100) / 100
            });
          }
          return out;
        })()
      };
    }
  };

  resize();
  requestAnimationFrame(frame);
  bridgeReady();
})();
