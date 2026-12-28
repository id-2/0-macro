import { A } from '@solidjs/router';
import { createRenderEffect, For } from 'solid-js';
import { setPageSeo } from '../../../app/utils/utilSeo';
import '../../marketing/components/light-page.css';
import { EXAMPLE_ROUTE, PRODUCT_GROUPS, STATES } from '../core/products';
import './directory.css';

export default function DirectoryPage() {
  createRenderEffect(() =>
    setPageSeo({
      title: 'Rox Directory · Выбор ИИ по данным',
      description:
        'Rox Directory поможет выбрать ИИ по данным: разобрать запуск, сравнить результаты, проверить идею и научиться на практике.',
      path: '/directory',
      lang: 'ru',
      // Until the first of the products launches.
      noindex: true,
    })
  );

  return (
    <div class="light-page directory" lang="ru">
      <header class="directory-hero">
        <h1>Выбирайте ИИ по данным</h1>
        <p>
          Rox Directory поможет разобрать запуск, сравнить результаты, проверить
          идею и научиться на практике. Данные, методика и ограничения будут
          рядом с выводом.
        </p>
        <p class="directory-state">
          rox.directory готовится к запуску. Здесь видно, из чего он будет
          состоять.
        </p>
      </header>

      <section class="directory-route">
        <h2>Пример пути от вопроса до проверки</h2>
        <ol>
          <For each={EXAMPLE_ROUTE}>
            {(stop) => (
              <li>
                <b>{stop.step}</b>
                <span>{stop.text}</span>
              </li>
            )}
          </For>
        </ol>
      </section>

      <For each={PRODUCT_GROUPS}>
        {(group) => (
          <section class="directory-group">
            <header>
              <h2>{group.title}</h2>
              <p>{group.text}</p>
            </header>
            <ul>
              <For each={group.products}>
                {(product) => (
                  <li>
                    <div>
                      <h3>{product.name}</h3>
                      <p>{product.kind}</p>
                    </div>
                    <div>
                      <p>{product.text}</p>
                      <p class="directory-limit">{product.limit}</p>
                    </div>
                    <dl>
                      <div>
                        <dt>Что получите</dt>
                        <dd>{product.outcome}</dd>
                      </div>
                      <div>
                        <dt>Готовность</dt>
                        <dd>{STATES[product.state]}</dd>
                      </div>
                      <div>
                        <dt>Будущий адрес</dt>
                        <dd>{product.address}</dd>
                      </div>
                    </dl>
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </For>

      <section class="directory-plugins">
        <div>
          <h2>Расширения и боты Rox</h2>
          <p>
            Каталог того, что можно добавить в Rox. У каждого пакета видно, к
            чему он получит доступ. Это часть другого продукта, Rox One Plugins.
          </p>
        </div>
        <A href="/plugins">Открыть каталог</A>
      </section>
    </div>
  );
}
