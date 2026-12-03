import { describe, expect, it } from "vitest";
import {
  blockOutcomeMessageKeys,
  sessionCompletedMessageKeys,
  streakMilestoneMessageKey,
} from "./messages";

describe("Mensagens positivas por situação (Fase 4)", () => {
  it("seleciona chaves calmas corretas para cada desfecho de bloco", () => {
    expect(blockOutcomeMessageKeys("advance", false)).toEqual({
      titleKey: "result.advanceTitle",
      subtitleKey: "result.advanceSubtitle",
    });
    expect(blockOutcomeMessageKeys("repeat", false)).toEqual({
      titleKey: "result.repeatTitle",
      subtitleKey: "result.repeatSubtitle",
    });
    expect(blockOutcomeMessageKeys("regress", false)).toEqual({
      titleKey: "result.regressTitle",
      subtitleKey: "result.regressSubtitle",
    });
    expect(blockOutcomeMessageKeys("advance", true)).toEqual({
      titleKey: "result.trackCompletedTitle",
      subtitleKey: "result.trackCompletedSubtitle",
    });
  });

  it("retorna chaves de conclusão da sessão diária", () => {
    expect(sessionCompletedMessageKeys()).toEqual({
      titleKey: "session.completedTitle",
      subtitleKey: "session.completedSubtitle",
    });
  });

  it("retorna marcos positivos apenas para 3, 7, 14 e 30 dias", () => {
    expect(streakMilestoneMessageKey(3)).toBe("streak.milestone3");
    expect(streakMilestoneMessageKey(7)).toBe("streak.milestone7");
    expect(streakMilestoneMessageKey(14)).toBe("streak.milestone14");
    expect(streakMilestoneMessageKey(30)).toBe("streak.milestone30");
    expect(streakMilestoneMessageKey(0)).toBeNull();
    expect(streakMilestoneMessageKey(1)).toBeNull();
    expect(streakMilestoneMessageKey(5)).toBeNull();
  });
});
