import { expect, test } from '@playwright/test';

test.describe('SIGNAL LOST — Multi-Player Cooperative & Responsive E2E', () => {
  test('3 players create/join room, copy code, ready up, launch, verify roles/clues isolation, reject invalid & solve valid puzzle, test chat/audio/responsive layouts', async ({
    browser,
  }) => {
    const ctx1 = await browser.newContext({ viewport: { width: 1440, height: 900 } }); // Desktop
    const ctx2 = await browser.newContext({ viewport: { width: 768, height: 1024 } }); // Tablet
    const ctx3 = await browser.newContext({ viewport: { width: 390, height: 844 } });  // Mobile

    const p1 = await ctx1.newPage();
    const p2 = await ctx2.newPage();
    const p3 = await ctx3.newPage();

    try {
      // 1. Navigation links & Landing page
      await p1.goto('/');
      await expect(p1.getByText('Your crew. Your mission. Your survival.')).toBeVisible();
      await p1.getByRole('link', { name: 'Leaderboards' }).click();
      await expect(p1.getByText('FLEET LEADERBOARDS')).toBeVisible();
      await p1.getByRole('link', { name: 'Daily Challenge' }).click();
      await expect(p1.getByText('DAILY FLEET CHALLENGE')).toBeVisible();

      // Sound mute/unmute toggle check
      const muteBtn = p1.getByRole('button', { name: /Mute game audio/i });
      await muteBtn.click();
      await expect(p1.getByRole('button', { name: /Unmute game audio/i })).toBeVisible();
      await p1.getByRole('button', { name: /Unmute game audio/i }).click();

      // 2. Guest auth for all 3 players
      const suffix = Math.random().toString(36).slice(2, 6);
      for (const [page, name] of [
        [p1, `Cap_${suffix}`],
        [p2, `Eng_${suffix}`],
        [p3, `Sci_${suffix}`],
      ] as const) {
        await page.goto('/auth?mode=guest');
        await page.getByPlaceholder('Cadet_Vega').fill(name);
        await page.getByRole('button', { name: 'Board as Guest' }).click();
        await page.waitForURL('**/lobby');
      }

      // 3. Host creates cooperative room & copies code
      await p1.getByRole('button', { name: /Create & Generate/i }).click();
      await p1.waitForURL(/\/room\/[A-Z0-9]{6}$/);
      const roomCode = p1.url().split('/').pop()!;
      expect(roomCode).toMatch(/^[A-Z0-9]{6}$/);
      await p1.getByRole('button', { name: roomCode }).click();

      // 4. Player 2 (tablet) & Player 3 (mobile) join via 6-char code
      for (const page of [p2, p3]) {
        await page.getByPlaceholder('E.G. AX7K92').fill(roomCode);
        await page.getByRole('button', { name: /Join Crew/i }).click();
        await page.waitForURL(`**/room/${roomCode}`);
      }

      // 5. Players 2 & 3 mark ready
      await p2.getByRole('button', { name: /Mark Ready/i }).click();
      await p3.getByRole('button', { name: /Mark Ready/i }).click();

      // 6. Host launches mission
      const launchBtn = p1.getByRole('button', { name: /Launch Mission/i });
      await expect(launchBtn).toBeEnabled();
      await launchBtn.click();

      // 7. Verify role isolation, Phaser canvas & AI/procedural indicator across viewports
      await expect(p1.getByText(/SECRET ROLE INTEL/i)).toBeVisible();
      await expect(p1.locator('canvas')).toBeVisible();
      await expect(p2.locator('canvas')).toBeVisible();
      await expect(p3.locator('canvas')).toBeVisible();

      await expect(p1.getByText('captain', { exact: true })).toBeVisible();
      await expect(p2.getByText('engineer', { exact: true })).toBeVisible();
      await expect(p3.getByText('scientist', { exact: true })).toBeVisible();

      await expect(
        p1.getByText(/Local AI Active: Ollama|Local AI Unavailable — Procedural Mission Generator Active/i)
      ).toBeVisible();

      // 8. Private clue isolation: Captain has Shorted Coil / Reactor / Bridge clues, NOT Scientist's ALPHA cipher
      await expect(p1.getByText(/Encrypted Key Fragment \[ALPHA\]/i)).toHaveCount(0);
      await expect(p3.getByText(/Encrypted Key Fragment \[ALPHA\]/i)).toBeVisible();

      // 9. Test moving to Engineering, submitting an INVALID circuit breaker config, and seeing rejection
      await p1.getByRole('button', { name: /Main Bus Circuit Repair/i }).first().click();
      await p1.getByRole('button', { name: 'Walk There' }).click();
      await p1.getByRole('button', { name: /Engage Breakers/i }).click();
      await expect(p1.getByText(/Breaker load mismatch/i)).toBeVisible();

      // 10. Read Captain's shorted coil clue (e.g., "leave Breaker B OFF"), engage the other 3 breakers, and solve!
      const clueText = await p1.locator('text=/leave Breaker [A-D] OFF/i').first().innerText();
      const match = clueText.match(/leave Breaker ([A-D]) OFF/i);
      expect(match).not.toBeNull();
      const shorted = match![1];
      for (const b of ['A', 'B', 'C', 'D']) {
        if (b !== shorted) {
          await p1.getByRole('button', { name: new RegExp(`Breaker ${b}`, 'i') }).click();
        }
      }
      await p1.getByRole('button', { name: /Engage Breakers/i }).click();
      await expect(p1.getByText(/stabilized by/i)).toBeVisible();
      await expect(p2.getByText(/STABILIZED/i).first()).toBeVisible();

      // 11. Real-time chat synchronization across all 3 clients
      await p2.getByPlaceholder('Share your clues...').fill('Circuit bus stabilized!');
      await p2.locator('form button[type="submit"]').last().click();
      await expect(p1.getByText('Circuit bus stabilized!')).toBeVisible();
      await expect(p3.getByText('Circuit bus stabilized!')).toBeVisible();

      // 12. Request tactical hint
      await p1.getByRole('button', { name: /AI Hint/i }).click();
      await expect(p1.getByText(/AI Tactical Hint:/i)).toBeVisible();

      // 13. Profile page accessible
      await p1.goto('/profile');
      await expect(p1.getByText('CREW DOSSIER & PROGRESSION')).toBeVisible();
    } finally {
      await ctx1.close();
      await ctx2.close();
      await ctx3.close();
    }
  });
});
