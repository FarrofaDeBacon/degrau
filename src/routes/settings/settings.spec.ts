import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setupI18n } from "$lib/i18n";
import {
  setBackupRepository,
  setPanelRepository,
  type BackupValidationReason,
} from "$lib/data";
import {
  configureMockBackupState,
  resetMockBackupState,
} from "$lib/data/mock-backup-repository";
import {
  configureMockPanelState,
  resetMockPanelState,
} from "$lib/data/mock-panel-repository";
import { panelSession } from "$lib/panel/session.svelte";
import SettingsPage from "./+page.svelte";

setupI18n();

describe("Tela de Configurações (/settings — Fases 6 e 8)", () => {
  beforeEach(() => {
    setBackupRepository(null);
    setPanelRepository(null);
    resetMockBackupState();
    resetMockPanelState();
    panelSession.resetAll();
  });

  it("executa backup com sucesso, atualiza data do último backup e exibe aviso de privacidade e armazenamento", async () => {
    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("backup-export-btn")).toBeInTheDocument();
      expect(screen.getByTestId("backup-privacy-notice")).toBeInTheDocument();
      expect(screen.getByTestId("storage-info-card")).toBeInTheDocument();
      expect(screen.getByTestId("about-card")).toBeInTheDocument();
    });

    expect(screen.getByTestId("last-backup-value")).toHaveTextContent(
      "Nenhum backup feito ainda",
    );
    expect(screen.getByTestId("about-version")).toHaveTextContent("0.14.0-dev");
    expect(screen.getByTestId("about-card")).toHaveTextContent(
      "Seus dados ficam só neste computador. O Degrau não usa internet.",
    );
    expect(screen.getByTestId("about-card")).toHaveTextContent("WebView2");

    await fireEvent.click(screen.getByTestId("backup-export-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("backup-export-success")).toHaveTextContent(
        "degrau-backup-20261204-090000.db",
      );
      expect(screen.getByTestId("last-backup-value")).not.toHaveTextContent(
        "Nenhum backup feito ainda",
      );
    });
  });

  it("lida calmamente com cancelamento do diálogo de backup sem gravar último backup", async () => {
    configureMockBackupState({ exportOutcome: "cancel" });
    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("backup-export-btn")).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("backup-export-btn"));

    await waitFor(() => {
      expect(
        screen.queryByTestId("backup-export-success"),
      ).not.toBeInTheDocument();
      expect(screen.getByTestId("last-backup-value")).toHaveTextContent(
        "Nenhum backup feito ainda",
      );
    });
  });

  it("permite inspecionar candidato, confirmar substituição + cópia de segurança e exibe mensagem de fechamento", async () => {
    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("backup-pick-btn")).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("backup-pick-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("backup-candidate-card")).toBeInTheDocument();
      expect(screen.getByTestId("backup-candidate-card")).toHaveTextContent(
        "2",
      );
      expect(screen.getByTestId("backup-candidate-card")).toHaveTextContent(
        "12",
      );
      expect(screen.getByTestId("backup-candidate-card")).toHaveTextContent(
        "3",
      );
    });

    await fireEvent.click(screen.getByTestId("backup-open-confirm-btn"));

    await waitFor(() => {
      expect(screen.getByRole("dialog")).toHaveTextContent("ATUAIS");
      expect(screen.getByRole("dialog")).toHaveTextContent(
        "cópia de segurança",
      );
    });

    await fireEvent.click(screen.getByTestId("restore-confirm-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("restore-closing-notice")).toHaveTextContent(
        "Pronto. O Degrau vai fechar; abra-o novamente para concluir",
      );
    });
  });

  it.each<[BackupValidationReason, string]>([
    ["not_sqlite", "não é um banco de dados SQLite válido"],
    ["corrupt", "está corrompido ou incompleto"],
    ["foreign_schema", "esquema incompatível"],
    ["newer_than_app", "versão mais nova do Degrau"],
    ["missing_tables", "faltam tabelas obrigatórias"],
  ])(
    "exibe mensagem calma e específica para arquivo inválido (%s)",
    async (reason, expectedSnippet) => {
      configureMockBackupState({ pickOutcome: reason });
      render(SettingsPage);

      await waitFor(() => {
        expect(screen.getByTestId("backup-pick-btn")).toBeInTheDocument();
      });

      await fireEvent.click(screen.getByTestId("backup-pick-btn"));

      await waitFor(() => {
        expect(screen.getByTestId("backup-invalid-alert")).toHaveTextContent(
          expectedSnippet,
        );
      });
    },
  );

  it("solicita PIN em Dialog ao escolher backup para restaurar quando PIN está configurado e prossegue após desbloqueio", async () => {
    configureMockPanelState({
      pinConfigured: true,
      pin: "2468",
      recoveryCode: "A7K3-M9P2-X4Q8",
    });

    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("backup-pick-btn")).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("backup-pick-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("pin-unlock-dialog")).toBeInTheDocument();
    });

    for (const d of ["2", "4", "6", "8"]) {
      await fireEvent.keyDown(window, { key: d });
    }
    await fireEvent.click(screen.getByTestId("keypad-confirm"));

    await waitFor(() => {
      expect(screen.getByTestId("backup-candidate-card")).toBeInTheDocument();
    });
  });

  it("copia informações técnicas para suporte sem dados pessoais pelo botão em Sobre", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    });

    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("support-copy-btn")).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByTestId("support-copy-btn"));

    await waitFor(() => {
      expect(screen.getByTestId("support-copy-feedback")).toBeInTheDocument();
    });

    expect(writeText).toHaveBeenCalledTimes(1);
    const copied = writeText.mock.calls[0][0] as string;
    expect(copied).toContain("Versão do app: 0.14.0-dev");
    expect(copied).toContain("Folhas pendentes/corrigidas:");
    expect(copied).not.toContain("Ana");
  });

  it("exibe o canal de build em Sobre (teste por padrão e produção quando canal='prod')", async () => {
    const firstRender = render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("about-channel")).toHaveTextContent(
        "Canal: teste",
      );
    });

    firstRender.unmount();

    configureMockBackupState({ channel: "prod" });
    render(SettingsPage);

    await waitFor(() => {
      expect(screen.getByTestId("about-channel")).toHaveTextContent(
        "Canal: produção",
      );
    });
  });
});
