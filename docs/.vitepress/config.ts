import { defineConfig, type DefaultTheme } from 'vitepress';

const repo = 'https://github.com/stescobedo92/SqlStudio';
const description =
  'A desktop SQL client for Microsoft SQL Server, Azure SQL Database and a local SQLite sample.';
const descripcion =
  'Un cliente SQL de escritorio para Microsoft SQL Server, Azure SQL Database y un ejemplo SQLite local.';

type Lang = 'en' | 'es';
/** A page title in English and Spanish. */
type Title = [en: string, es: string];
interface Section {
  title: Title;
  items: [path: string, title: Title][];
}

// One site map for both languages. Spanish pages live under /es/ with the
// same relative paths, so the language switch lands on the same page.
const sections: Section[] = [
  {
    title: ['Getting started', 'Primeros pasos'],
    items: [
      ['guide/', ['Overview', 'Descripción general']],
      ['guide/install', ['Install', 'Instalación']],
      ['guide/first-query', ['Your first query', 'Tu primera consulta']],
      ['guide/interface', ['The interface', 'La interfaz']],
    ],
  },
  {
    title: ['Connections', 'Conexiones'],
    items: [
      ['connect/', ['Connect to a server', 'Conectarse a un servidor']],
      ['connect/azure', ['Azure SQL and Entra ID', 'Azure SQL y Entra ID']],
      ['connect/saved-connections', ['Saved connections', 'Conexiones guardadas']],
      ['connect/environments', ['Environment tags', 'Etiquetas de entorno']],
    ],
  },
  {
    title: ['Editor', 'Editor'],
    items: [
      ['editor/', ['Edit scripts', 'Editar scripts']],
      ['editor/find-replace', ['Find, replace and go to line', 'Buscar, reemplazar e ir a la línea']],
      ['editor/autocomplete', ['Autocompletion', 'Autocompletado']],
      ['editor/formatting', ['Format SQL', 'Formatear SQL']],
      ['editor/snippets', ['Snippets', 'Fragmentos']],
      ['editor/ask-ai', ['Ask AI to edit', 'Preguntar a la IA']],
      ['editor/palette', ['Command palette', 'Paleta de comandos']],
      ['editor/analysis', ['T-SQL analysis', 'Análisis de T-SQL']],
    ],
  },
  {
    title: ['Run queries', 'Ejecutar consultas'],
    items: [
      ['run/', ['Execute scripts', 'Ejecutar scripts']],
      ['run/results', ['Results, JSON and messages', 'Resultados, JSON y mensajes']],
      ['run/charts', ['Chart results', 'Graficar resultados']],
      ['run/edit-data', ['Edit data in the grid', 'Editar datos en la cuadrícula']],
      ['run/export', ['Export all rows', 'Exportar todas las filas']],
      ['run/parameters', ['Query parameters', 'Parámetros de consulta']],
      ['run/transactions', ['Transactions', 'Transacciones']],
      ['run/production', ['Production guard', 'Protección de Producción']],
      ['run/history', ['Query history', 'Historial de consultas']],
    ],
  },
  {
    title: ['Object Explorer', 'Explorador de objetos'],
    items: [
      ['explore/', ['Browse objects', 'Explorar objetos']],
      ['explore/scripting', ['Script objects', 'Generar scripts']],
      ['explore/schema-compare', ['Compare schemas', 'Comparar esquemas']],
      ['explore/reports', ['Reports', 'Informes']],
      ['explore/activity-monitor', ['Live Activity Monitor', 'Monitor de actividad en vivo']],
      ['explore/databases', ['Create databases', 'Crear bases de datos']],
    ],
  },
  {
    title: ['Performance', 'Rendimiento'],
    items: [
      ['performance/plans', ['Execution plans', 'Planes de ejecución']],
      ['performance/compare-plans', ['Compare plans', 'Comparar planes']],
      ['performance/statistics', ['I/O and time statistics', 'Estadísticas de E/S y tiempo']],
      ['performance/explain', ['Explain a plan', 'Explicar un plan']],
    ],
  },
  {
    title: ['AI assistant', 'Asistente de IA'],
    items: [
      ['ai/', ['Set up the assistant', 'Configurar el asistente']],
      ['ai/ask', ['Ask mode', 'Modo Preguntar']],
      ['ai/agent', ['Agent mode', 'Modo Agente']],
      ['ai/explain-error', ['Explain an error', 'Explicar un error']],
      ['ai/privacy', ['Control access to your data', 'Controlar el acceso a tus datos']],
    ],
  },
  {
    title: ['More', 'Más'],
    items: [
      ['git', ['Work with Git', 'Trabajar con Git']],
      ['security', ['Security and privacy', 'Seguridad y privacidad']],
      ['changelog', ['Changelog', 'Historial de cambios']],
    ],
  },
  {
    title: ['Tutorials', 'Tutoriales'],
    items: [
      ['tutorials/', ['All tutorials', 'Todos los tutoriales']],
      ['tutorials/sample-report', ['Build a report on the sample', 'Crear un informe con el ejemplo']],
      ['tutorials/localdb', ['Connect to LocalDB', 'Conectarse a LocalDB']],
      ['tutorials/joins-autocomplete', ['Write joins with autocompletion', 'Escribir joins con autocompletado']],
      ['tutorials/batches-transactions', ['Batches and transactions', 'Lotes y transacciones']],
      ['tutorials/production', ['Work safely on Production', 'Trabajar con seguridad en Producción']],
      ['tutorials/tune-query', ['Tune a slow query', 'Optimizar una consulta lenta']],
      ['tutorials/agent-task', ['Run an Agent task', 'Ejecutar una tarea del Agente']],
      ['tutorials/git-scripts', ['Version scripts with Git', 'Versionar scripts con Git']],
    ],
  },
  {
    title: ['Reference', 'Referencia'],
    items: [
      ['reference/shortcuts', ['Keyboard shortcuts', 'Atajos de teclado']],
      ['reference/menus', ['Menus', 'Menús']],
      ['reference/files', ['Files and storage', 'Archivos y almacenamiento']],
      ['reference/limits', ['Limits', 'Límites']],
      ['reference/faq', ['FAQ', 'Preguntas frecuentes']],
    ],
  },
  {
    title: ['Develop', 'Desarrollo'],
    items: [
      ['develop/architecture', ['Architecture', 'Arquitectura']],
      ['develop/build', ['Build from source', 'Compilar desde el código']],
      ['develop/testing', ['Testing', 'Pruebas']],
      ['develop/releases', ['Releases', 'Versiones']],
    ],
  },
];

const index: Record<Lang, number> = { en: 0, es: 1 };
const prefix: Record<Lang, string> = { en: '/', es: '/es/' };

function sidebar(lang: Lang): DefaultTheme.SidebarItem[] {
  return sections.map((section) => ({
    text: section.title[index[lang]],
    collapsed: false,
    items: section.items.map(([path, title]) => ({
      text: title[index[lang]],
      link: prefix[lang] + path,
    })),
  }));
}

function nav(lang: Lang): DefaultTheme.NavItem[] {
  const es = lang === 'es';
  const p = prefix[lang];
  return [
    { text: es ? 'Guía' : 'Guide', link: `${p}guide/`, activeMatch: `^${p}(guide|connect|editor|run|explore|performance|ai)/` },
    { text: es ? 'Tutoriales' : 'Tutorials', link: `${p}tutorials/`, activeMatch: `^${p}tutorials/` },
    { text: es ? 'Referencia' : 'Reference', link: `${p}reference/shortcuts`, activeMatch: `^${p}reference/` },
    { text: es ? 'Desarrollo' : 'Develop', link: `${p}develop/architecture`, activeMatch: `^${p}develop/` },
    {
      text: 'v1.0.0',
      items: [
        { text: es ? 'Descargas' : 'Downloads', link: `${repo}/releases/latest` },
        { text: es ? 'Historial de cambios' : 'Changelog', link: `${p}changelog` },
        { text: es ? 'Notificar un problema' : 'Report an issue', link: `${repo}/issues` },
      ],
    },
  ];
}

function footer(lang: Lang): DefaultTheme.Footer {
  const es = lang === 'es';
  return {
    message:
      `${es ? 'Licencias de terceros' : 'Third-party licenses'}: ` +
      `<a href="${repo}/blob/master/docs/WarpUI-LICENSE-MIT.txt">WarpUI (MIT)</a> · ` +
      `<a href="${repo}/blob/master/assets/icons/LICENSE">Lucide (ISC)</a>`,
    copyright: 'Copyright © 2026 Sergio Triana Escobedo',
  };
}

export default defineConfig({
  title: 'SQL Studio',
  description,
  base: '/SqlStudio/',
  cleanUrls: true,
  lastUpdated: true,
  // Release notes stay where README.md and .github/scripts/release.py read them.
  srcExclude: ['releases/**'],

  head: [
    ['link', { rel: 'icon', type: 'image/png', href: '/SqlStudio/sql-studio.png' }],
    ['meta', { name: 'theme-color', content: '#1666c1' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'SQL Studio' }],
    ['meta', { property: 'og:title', content: 'SQL Studio' }],
    ['meta', { property: 'og:description', content: description }],
    ['meta', { property: 'og:image', content: 'https://stescobedo92.github.io/SqlStudio/screenshots/en/overview.png' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
  ],

  locales: {
    root: {
      label: 'English',
      lang: 'en-US',
      themeConfig: {
        nav: nav('en'),
        sidebar: { '/': sidebar('en') },
        footer: footer('en'),
      },
    },
    es: {
      label: 'Español',
      lang: 'es-ES',
      link: '/es/',
      title: 'SQL Studio',
      description: descripcion,
      themeConfig: {
        nav: nav('es'),
        sidebar: { '/es/': sidebar('es') },
        footer: footer('es'),
        editLink: {
          pattern: 'https://github.com/stescobedo92/SqlStudio/edit/master/docs/:path',
          text: 'Editar esta página en GitHub',
        },
        outline: { level: [2, 3], label: 'En esta página' },
        docFooter: { prev: 'Página anterior', next: 'Página siguiente' },
        lastUpdated: { text: 'Última actualización' },
        darkModeSwitchLabel: 'Apariencia',
        lightModeSwitchTitle: 'Cambiar al tema claro',
        darkModeSwitchTitle: 'Cambiar al tema oscuro',
        sidebarMenuLabel: 'Menú',
        returnToTopLabel: 'Volver arriba',
        langMenuLabel: 'Cambiar idioma',
        skipToContentLabel: 'Ir al contenido',
        externalLinkIcon: true,
        notFound: {
          title: 'PÁGINA NO ENCONTRADA',
          quote: 'La página que buscas no existe o cambió de dirección.',
          linkLabel: 'Ir al inicio',
          linkText: 'Volver al inicio',
        },
      },
    },
  },

  themeConfig: {
    logo: { src: '/sql-studio.png', alt: '' },
    siteTitle: 'SQL Studio',
    socialLinks: [{ icon: 'github', link: repo }],
    externalLinkIcon: true,
    editLink: {
      pattern: 'https://github.com/stescobedo92/SqlStudio/edit/master/docs/:path',
      text: 'Edit this page on GitHub',
    },
    outline: { level: [2, 3], label: 'On this page' },
    search: {
      provider: 'local',
      options: {
        locales: {
          es: {
            translations: {
              button: {
                buttonText: 'Buscar',
                buttonAriaLabel: 'Buscar en la documentación',
              },
              modal: {
                displayDetails: 'Mostrar la lista detallada',
                resetButtonTitle: 'Borrar la búsqueda',
                backButtonTitle: 'Cerrar la búsqueda',
                noResultsText: 'No hay resultados para',
                footer: {
                  selectText: 'Seleccionar',
                  selectKeyAriaLabel: 'Intro',
                  navigateText: 'Navegar',
                  navigateUpKeyAriaLabel: 'Flecha arriba',
                  navigateDownKeyAriaLabel: 'Flecha abajo',
                  closeText: 'Cerrar',
                  closeKeyAriaLabel: 'Esc',
                },
              },
            },
          },
        },
      },
    },
  },
});
