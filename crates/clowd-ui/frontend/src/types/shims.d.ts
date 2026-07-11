declare module 'markdown-it-link-attributes' {
  import type MarkdownIt from 'markdown-it'
  interface LinkAttributesOptions {
    matcher?: (href: string, config: LinkAttributesOptions) => boolean
    attrs?: Record<string, string>
    pattern?: RegExp
  }
  const plugin: MarkdownIt.PluginWithOptions<LinkAttributesOptions | LinkAttributesOptions[]>
  export default plugin
}
