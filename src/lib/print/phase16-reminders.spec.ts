import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/svelte";
import { get } from "svelte/store";
import { _, setupI18n } from "$lib/i18n";
import {
  buildTrackReminders,
  planReminderPages,
  trackHasReminders,
} from "./reminders";
import RemindersDoc from "$lib/ui/RemindersDoc.svelte";
import type { Track } from "$lib/data";

setupI18n();

describe("Fase 16 — Folha de lembretes (A4 retrato, até 8 etapas/página, 1–2 páginas)", () => {
  it("oferece lembretes apenas para as 5 trilhas com exemplos e omite soma, subtração, multiplicação e divisão", () => {
    const withoutReminders: Track[] = [
      "addition",
      "subtraction",
      "multiplication",
      "division",
    ];
    const withReminders: Track[] = [
      "factors",
      "fractions",
      "decimals",
      "percent",
      "powers",
    ];

    for (const track of withoutReminders) {
      expect(trackHasReminders(track)).toBe(false);
      expect(buildTrackReminders(get(_), track)).toEqual([]);
    }

    for (const track of withReminders) {
      expect(trackHasReminders(track)).toBe(true);
      const items = buildTrackReminders(get(_), track);
      expect(items.length).toBeGreaterThan(0);
      const pages = planReminderPages(items);
      expect(pages.length).toBeGreaterThanOrEqual(1);
      expect(pages.length).toBeLessThanOrEqual(2);
      for (const page of pages) {
        expect(page.length).toBeLessThanOrEqual(8);
      }
    }
  });

  it("planReminderPages distribui equilibradamente em até 8 etapas por página", () => {
    expect(
      planReminderPages(Array.from({ length: 8 }, (_, i) => i)).map(
        (p) => p.length,
      ),
    ).toEqual([8]);
    expect(
      planReminderPages(Array.from({ length: 12 }, (_, i) => i)).map(
        (p) => p.length,
      ),
    ).toEqual([6, 6]);
    expect(
      planReminderPages(Array.from({ length: 15 }, (_, i) => i)).map(
        (p) => p.length,
      ),
    ).toEqual([8, 7]);
    expect(
      planReminderPages(Array.from({ length: 16 }, (_, i) => i)).map(
        (p) => p.length,
      ),
    ).toEqual([8, 8]);
    expect(planReminderPages([])).toEqual([]);
  });

  it("RemindersDoc renderiza factors (1p), fractions (2p com frações/lacunas) e powers (2p com <sup> e √) via FractionText", () => {
    // factors: 8 etapas -> 1 página
    const rFactors = render(RemindersDoc, { props: { track: "factors" } });
    expect(rFactors.getAllByTestId("reminders-page")).toHaveLength(1);
    expect(
      rFactors.container.querySelectorAll(".print-reminder-item"),
    ).toHaveLength(8);
    expect(rFactors.getByTestId("reminders-track-name")).toHaveTextContent(
      "Múltiplos e divisores",
    );
    expect(rFactors.container.textContent).toContain("MMC(4, 6)");
    rFactors.unmount();

    // fractions: 16 etapas -> 2 páginas (8 + 8) com frações empilhadas e caixas de lacuna
    const rFractions = render(RemindersDoc, { props: { track: "fractions" } });
    const fracPages = rFractions.getAllByTestId("reminders-page");
    expect(fracPages).toHaveLength(2);
    expect(fracPages[0].querySelectorAll(".print-reminder-item")).toHaveLength(
      8,
    );
    expect(fracPages[1].querySelectorAll(".print-reminder-item")).toHaveLength(
      8,
    );
    expect(
      rFractions.container.querySelectorAll(".fraction-stacked").length,
    ).toBeGreaterThan(0);
    expect(
      rFractions.container.querySelectorAll('[data-blank-box="true"]').length,
    ).toBeGreaterThan(0);
    rFractions.unmount();

    // powers: 12 etapas -> 2 páginas (6 + 6) com expoentes <sup> e raiz √
    const rPowers = render(RemindersDoc, { props: { track: "powers" } });
    const powPages = rPowers.getAllByTestId("reminders-page");
    expect(powPages).toHaveLength(2);
    expect(powPages[0].querySelectorAll(".print-reminder-item")).toHaveLength(
      6,
    );
    expect(powPages[1].querySelectorAll(".print-reminder-item")).toHaveLength(
      6,
    );
    expect(
      rPowers.container.querySelectorAll("sup.math-exp").length,
    ).toBeGreaterThan(0);
    expect(rPowers.container.textContent).toContain("√");
    rPowers.unmount();

    // addition (sem exemplos): 0 páginas
    const rAdd = render(RemindersDoc, { props: { track: "addition" } });
    expect(screen.queryAllByTestId("reminders-page")).toHaveLength(0);
    rAdd.unmount();
  });
});
