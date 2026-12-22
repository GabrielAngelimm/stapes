import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { pull, walk } from "./fader";

describe("pull", () => {
  /** Um trilho de 200 px, a partir de x = 100, com uma capa de 16 px no meio. */
  function build() {
    const cap = Object.assign(new EventTarget(), {
      contains: (target: unknown) => target === cap,
      getBoundingClientRect: () => ({ left: 192, width: 16 }),
    });
    const rail = Object.assign(new EventTarget(), {
      querySelector: () => cap,
      getBoundingClientRect: () => ({ left: 100, width: 200 }),
      setPointerCapture: () => {},
      releasePointerCapture: () => {},
    });
    const told: string[] = [];
    const { destroy } = pull(rail as unknown as HTMLElement, {
      onmove: (at) => told.push(`anda ${at}`),
      ondrop: (at) => told.push(`solta ${at}`),
      oncancel: () => told.push("desiste"),
    });
    const send = (type: string, clientX: number, { pointerId = 1, target = rail as EventTarget } = {}) => {
      const event = Object.assign(new Event(type), { button: 0, clientX, pointerId });
      rail.dispatchEvent(Object.defineProperty(event, "target", { value: target }));
    };
    return { cap, told, destroy, send };
  }

  beforeEach(() => void vi.stubGlobal("window", new EventTarget()));
  afterEach(() => void vi.unstubAllGlobals());

  it("leva a capa até o ponto apertado e acompanha a mão", () => {
    const { told, send } = build();
    send("pointerdown", 150);
    send("pointermove", 250);
    send("pointerup", 260);
    send("lostpointercapture", 260);
    expect(told).toEqual(["anda 0.25", "anda 0.75", "solta 0.8"]);
  });

  it("pega a capa por onde ela foi apertada, sem a puxar para debaixo da mão", () => {
    const { cap, told, send } = build();
    send("pointerdown", 206, { target: cap });
    send("pointermove", 216);
    send("pointerup", 216);
    expect(told).toEqual(["anda 0.55", "solta 0.55"]);
  });

  it("segurar a capa e soltar não muda nada", () => {
    const { cap, told, send } = build();
    send("pointerdown", 206, { target: cap });
    send("pointermove", 206);
    send("pointerup", 206);
    expect(told).toEqual(["desiste"]);
  });

  it("com Esc, desiste do arrasto, e quem está em volta não chega a saber", () => {
    const { told, send } = build();
    /** Aperta Esc e diz se quem está em volta da capa chega a saber. */
    const press = () => {
      const event = Object.assign(new Event("keydown", { cancelable: true }), { key: "Escape" });
      window.dispatchEvent(event);
      return !event.cancelBubble;
    };
    expect(press()).toBe(true);
    send("pointerdown", 150);
    expect(press()).toBe(false);
    send("pointerup", 180);
    expect(told).toEqual(["anda 0.25", "desiste"]);
  });

  it("um segundo dedo não disputa a capa", () => {
    const { told, send } = build();
    send("pointerdown", 150);
    send("pointerdown", 250, { pointerId: 2 });
    send("pointermove", 260, { pointerId: 2 });
    send("pointerup", 150);
    expect(told).toEqual(["anda 0.25", "solta 0.25"]);
  });

  it("um fader que sai da tela no meio do arrasto desiste dele", () => {
    const { told, send, destroy } = build();
    send("pointerdown", 150);
    destroy();
    send("pointerup", 200);
    expect(told).toEqual(["anda 0.25", "desiste"]);
  });
});

describe("walk", () => {
  function build() {
    const cap = new EventTarget();
    const onstep = vi.fn();
    const onsettle = vi.fn();
    walk(cap as HTMLElement, { onstep, onsettle });
    /** Aperta uma tecla e diz se a capa ficou com ela. */
    const press = (key: string, repeat = false) =>
      !cap.dispatchEvent(Object.assign(new Event("keydown", { cancelable: true }), { key, repeat }));
    return { cap, onstep, onsettle, press };
  }

  it("anda de um em um com as setas, mais com as páginas e até as pontas com Home e End", () => {
    const { onstep, press } = build();
    for (const key of ["ArrowRight", "ArrowDown", "PageUp", "Home", "End"]) expect(press(key)).toBe(true);
    expect(onstep.mock.calls.map(([step]) => step)).toEqual([
      { way: "higher", stride: "fine" },
      { way: "lower", stride: "fine" },
      { way: "higher", stride: "wide" },
      { way: "lower", stride: "end" },
      { way: "higher", stride: "end" },
    ]);
  });

  it("deixa as outras teclas para quem está em volta", () => {
    const { onstep, press } = build();
    expect([press("Escape"), press("Tab")]).toEqual([false, false]);
    expect(onstep).not.toHaveBeenCalled();
  });

  it("uma tecla segurada só vale onde a capa parou, e uma batida já vale", () => {
    const { cap, onstep, onsettle, press } = build();
    press("ArrowRight");
    cap.dispatchEvent(new Event("keyup"));
    expect(onsettle).not.toHaveBeenCalled();
    press("ArrowRight");
    press("ArrowRight", true);
    press("ArrowRight", true);
    expect(onstep.mock.calls.map(([, held]) => held)).toEqual([false, false, true, true]);
    expect(onsettle).not.toHaveBeenCalled();
    cap.dispatchEvent(new Event("keyup"));
    cap.dispatchEvent(new Event("blur"));
    expect(onsettle).toHaveBeenCalledOnce();
  });

  it("perder o foco com a tecla segurada é soltá-la", () => {
    const { cap, onsettle, press } = build();
    press("ArrowLeft", true);
    cap.dispatchEvent(new Event("blur"));
    expect(onsettle).toHaveBeenCalledOnce();
  });
});
