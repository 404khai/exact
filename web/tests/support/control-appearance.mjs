import {expect, test} from 'bun:test';

export function controlAppearance(publish,visit){
  test('only explicitly stepper-free number inputs hide the native spin buttons', async () => {
    const html = publish('numeric-steppers', `component App:
    view:
      column:
        input type="number" aria-label="Default" value="3" width=64 height=30
        input type="number" aria-label="Count" value="3" width=64 height=30 appearance="textfield"
        input type="number" aria-label="Custom" value="3" width=64 height=30 appearance="none" background-color="#eeeeee"
  `, false);
    expect(html.match(/::-webkit-inner-spin-button/g)?.length).toBe(2);
    expect(html.match(/::-webkit-outer-spin-button/g)?.length).toBe(2);
    await visit(html, async (page, url) => {
      await page.goto(url.href);
      for (const name of ['Default','Count','Custom']) {
        const field = page.getByRole('spinbutton', {name});
        expect(await field.evaluate(n=>getComputedStyle(n).width)).toBe('64px');
        expect(await field.getAttribute('data-exact-control') === null).toBe(name === 'Default');
        await field.hover({position:{x:56,y:15}});
        await page.keyboard.press('Tab');
        expect(await field.evaluate(n=>n.matches(':focus-visible'))).toBe(true);
        await page.keyboard.press('ArrowUp');
        expect(await field.inputValue()).toBe('4');
      }
    });
  });
}
