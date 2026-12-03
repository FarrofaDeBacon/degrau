import type { Outcome } from "$lib/data";

export interface PositiveMessageKeys {
  titleKey: string;
  subtitleKey: string;
}

export function blockOutcomeMessageKeys(
  outcome: Outcome,
  trackCompleted: boolean,
): PositiveMessageKeys {
  if (trackCompleted) {
    return {
      titleKey: "result.trackCompletedTitle",
      subtitleKey: "result.trackCompletedSubtitle",
    };
  }
  switch (outcome) {
    case "advance":
      return {
        titleKey: "result.advanceTitle",
        subtitleKey: "result.advanceSubtitle",
      };
    case "repeat":
      return {
        titleKey: "result.repeatTitle",
        subtitleKey: "result.repeatSubtitle",
      };
    case "regress":
      return {
        titleKey: "result.regressTitle",
        subtitleKey: "result.regressSubtitle",
      };
  }
}

export function sessionCompletedMessageKeys(): PositiveMessageKeys {
  return {
    titleKey: "session.completedTitle",
    subtitleKey: "session.completedSubtitle",
  };
}

/**
 * Retorna a chave de mensagem positiva para marcos de sequência (3, 7, 14, 30 dias),
 * ou `null` fora dos marcos. Nunca exibe mensagem negativa ou de culpa.
 */
export function streakMilestoneMessageKey(streakDays: number): string | null {
  switch (streakDays) {
    case 3:
      return "streak.milestone3";
    case 7:
      return "streak.milestone7";
    case 14:
      return "streak.milestone14";
    case 30:
      return "streak.milestone30";
    default:
      return null;
  }
}
