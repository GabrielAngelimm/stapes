import { describe, expect, it } from "vitest";

import {
  describeSource,
  describeState,
  describeWhen,
  formatAdjustment,
  formatAmount,
  formatGain,
  formatGainValue,
  formatLufs,
  meterPosition,
} from "./format";

describe("formatGain", () => {
  it("usa o sinal tipográfico de menos e vírgula decimal", () => {
    expect(formatGain(-8.6)).toBe("−8,6 dB");
  });
  it("mostra o sinal de mais em ajustes positivos", () => {
    expect(formatGain(0.5)).toBe("+0,5 dB");
  });
  it("trata ganhos que arredondam para zero como zero, sem sinal", () => {
    expect(formatGain(-0.04)).toBe("0,0 dB");
  });
  it("mostra o ajuste fino sempre com sinal", () => {
    expect(formatAdjustment(0)).toBe("+0,0 dB");
    expect(formatAdjustment(-1.5)).toBe("−1,5 dB");
  });
  it("escreve um corte sem sinal no meio de uma frase", () => {
    expect(formatAmount(-1.5)).toBe("1,5 dB");
  });
  it("tem uma versão só com o número para o mostrador", () => {
    expect(formatGainValue(-12)).toBe("−12,0");
  });
});

describe("formatLufs", () => {
  it("arredonda e usa o menos tipográfico", () => {
    expect(formatLufs(-21.2)).toBe("−21 LUFS");
  });
});

describe("meterPosition", () => {
  it("põe a referência padrão no segmento 18 de 32", () => {
    expect(meterPosition(-21)).toBe(18 / 32);
  });
  it("limita a escala nas pontas", () => {
    expect(meterPosition(-80)).toBe(0);
    expect(meterPosition(10)).toBe(1);
  });
});

describe("textos de estado", () => {
  it("descreve a origem do perfil", () => {
    expect(describeSource({ kind: "community", measurements: 2418 })).toBe(
      "Perfil da comunidade · 2.418 medições",
    );
    expect(describeSource({ kind: "unknown" })).toBe("Primeira vez · escudo cego");
  });
  it("descreve o estado sem caixa alta", () => {
    expect(describeState({ kind: "measuring", heardSeconds: 14, neededSeconds: 20 })).toEqual({ text: "Medindo · 14 de 20 s", tone: "wait" });
    expect(describeState({ kind: "protecting" })).toEqual({ text: "Protegendo", tone: "on" });
  });
  it("descreve quando o jogo foi visto", () => {
    const now = new Date(2026, 10, 29, 22, 0).getTime();
    expect(describeWhen(new Date(2026, 10, 28, 20, 0).getTime(), now)).toBe("ontem");
    expect(describeWhen(new Date(2026, 10, 25, 20, 0).getTime(), now)).toBe("há 4 dias");
  });
});
