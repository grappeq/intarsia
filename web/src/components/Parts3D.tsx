import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { PlacedModel } from "../core/types";
import { partsBox, shownNote, viewDistance, type Shown } from "../model/shown";
import { useMeshes } from "../model/useOutlines";
import type { KeptCamera } from "./Viewer3D";

/** The colour of a part: apart from every wood, as a thing that is not yet cut. */
const PART = "#5b7ea3";

interface Props {
  /** The stock's size along X and Y and its thickness, mm. */
  stock: [number, number, number];
  /** The colour of the wood, as #rrggbb. */
  color: string;
  models: PlacedModel[];
  /** Filled in as the camera is moved, and read when the view is set up again. */
  keepCamera?: KeptCamera;
}

/** The stock as a block that can be seen through, with the parts of the 3D models where they lie in it. Z is up from the stock's bottom. */
export function Parts3D({ stock, color, models, keepCamera }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const meshes = useMeshes(models);
  const [broken, setBroken] = useState(false);
  // The parts that can be shown, each with where it lies.
  const now: Shown[] = [];
  let reading = 0;
  for (const model of models) {
    const known = meshes.get(model.id);
    if (!known) reading++;
    else if ("outlines" in known) now.push({ triangles: known.outlines, at: [model.at[0], model.at[1], model.lift ?? 0] });
  }
  // While a part that was turned or stood anew is being worked out, what was shown stays: a part does not blink out and in.
  const shown = useRef<Shown[]>([]);
  if (reading === 0 || shown.current.length === 0) shown.current = now;
  const parts = shown.current;
  // What the scene is made of: it is made anew only when this changes.
  const key = parts.map((part) => `${part.triangles.length}:${part.triangles[0]}:${part.triangles[part.triangles.length - 1]}:${part.at.join(",")}`).join("|");
  const [width, depth, thickness] = stock;

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      // A browser that draws no 3D: said, and the drawing is still there.
      setBroken(true);
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    el.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a66, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    scene.add(sun);

    // The parts, solid.
    for (const part of shown.current) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(part.triangles, 3));
      geometry.computeVertexNormals();
      const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: PART, roughness: 0.6, metalness: 0.1, side: THREE.DoubleSide, flatShading: true }));
      mesh.position.set(...part.at);
      scene.add(mesh);
    }
    // The stock, seen through, with its edges drawn. Last, so that the parts show through it.
    const block = new THREE.BoxGeometry(Math.max(width, 1e-3), Math.max(depth, 1e-3), Math.max(thickness, 1e-3));
    block.translate(width / 2, depth / 2, thickness / 2);
    const wood = new THREE.Mesh(block, new THREE.MeshStandardMaterial({ color, transparent: true, opacity: 0.3, depthWrite: false, roughness: 0.9 }));
    wood.renderOrder = 1;
    scene.add(wood);
    scene.add(new THREE.LineSegments(new THREE.EdgesGeometry(block), new THREE.LineBasicMaterial({ color: getComputedStyle(el).color, transparent: true, opacity: 0.6 })));

    // All of it in view: the stock, and a part that reaches out of it, sideways or above.
    const [low, high] = partsBox([width, depth, thickness], shown.current);
    const centre = new THREE.Vector3((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2);
    const spans: [number, number, number] = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
    const reach = Math.max(...spans, 1e-3);
    sun.position.set(centre.x - reach, centre.y - reach * 0.6, centre.z + reach * 1.2);
    const camera = new THREE.PerspectiveCamera(35, 1, reach / 100, reach * 40);
    camera.up.set(0, 0, 1);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.copy(centre);
    let userMoved = false;
    controls.addEventListener("start", () => (userMoved = true));
    if (keepCamera?.position && keepCamera.target) {
      camera.position.set(...keepCamera.position);
      controls.target.set(...keepCamera.target);
      controls.update();
      userMoved = true;
    }
    const render = () => renderer.render(scene, camera);
    controls.addEventListener("change", () => {
      if (keepCamera && userMoved) {
        keepCamera.position = camera.position.toArray();
        keepCamera.target = controls.target.toArray();
      }
      render();
    });
    const frame = () => {
      camera.position.copy(centre).add(new THREE.Vector3(0, -0.77, 0.64).multiplyScalar(viewDistance(spans, camera.fov, camera.aspect)));
      controls.update();
    };
    const resize = () => {
      const { clientWidth: w, clientHeight: h } = el;
      if (w === 0 || h === 0) return;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      if (!userMoved) frame();
      render();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(el);
    resize();

    return () => {
      observer.disconnect();
      controls.dispose();
      scene.traverse((object) => {
        const item = object as THREE.Mesh | THREE.LineSegments;
        item.geometry?.dispose();
        const material = item.material;
        if (Array.isArray(material)) material.forEach((m) => m.dispose());
        else material?.dispose();
      });
      renderer.dispose();
      // Given back at once: a browser holds only so many of these, and the scene is made anew with every change to a part.
      renderer.forceContextLoss();
      renderer.domElement.remove();
    };
    // `key` stands for the parts: their triangles and where they lie.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, width, depth, thickness, color, keepCamera]);

  const note = broken ? "This browser cannot show 3D." : shownNote(models.length, now.length, reading);
  return (
    <div className="parts-3d" ref={host} role="img" aria-label="The stock in 3D, with the parts of the models in it">
      {note && <p className="parts-3d-note">{note}</p>}
    </div>
  );
}
