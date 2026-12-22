import { expect, it } from "vitest";

import { PROTOCOL_VERSION, type ToEngine, type ToUi } from "./protocol";
import { TO_ENGINE, TO_UI } from "./protocol.samples";

// Os exemplos vêm do Rust. Que cada um deles cabe nos tipos daqui, quem confere é o compilador.

it("as telas e o motor falam a mesma versão", () => {
  expect(TO_UI).toContainEqual(expect.objectContaining({ type: "hello", protocol: PROTOCOL_VERSION }));
});

it("o motor conhece cada mensagem que as telas recebem ou mandam", () => {
  const received: Record<ToUi["type"], true> = {
    hello: true,
    snapshot: true,
    meter: true,
    showPanel: true,
    gameOpened: true,
    library: true,
  };
  const sent: Record<ToEngine["type"], true> = {
    hello: true,
    setReference: true,
    setBlindShield: true,
    setLaunchNotice: true,
    setStartWithWindows: true,
    setAdjustment: true,
    remeasure: true,
    ignore: true,
    protect: true,
    notAGame: true,
    isAGame: true,
  };
  const types = (messages: { type: string }[]) => messages.map(({ type }) => type).toSorted();
  expect(types(TO_UI)).toEqual(Object.keys(received).toSorted());
  expect(types(TO_ENGINE)).toEqual(Object.keys(sent).toSorted());
});
