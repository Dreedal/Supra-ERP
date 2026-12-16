/*! SPDX-License-Identifier: MIT OR Apache-2.0 */
// SUPRA Brand Runtime: Tradução completa pt-BR da interface + garantia do tema SUPRA Clean Canvas.

const PT_BR_EXACT: Record<string, string> = {
  // Login & Auth
  "Sign in": "Entrar",
  "Enter your credentials to continue": "Informe suas credenciais para continuar",
  "Email or login": "E-mail ou usuário",
  "Password": "Senha",
  "Show": "Mostrar",
  "Hide": "Ocultar",
  "Log out": "Sair",
  "Sign out": "Sair",
  "Preferences": "Preferências",
  "My Profile": "Meu Perfil",

  // App Launcher & Categories
  "All Apps": "Todos os Apps",
  "Productivity": "Produtividade",
  "Operations": "Operações",
  "Finance": "Financeiro",
  "HR & People": "RH & Pessoas",
  "Administration": "Administração",
  "Search apps and menus…": "Pesquisar apps e menus…",
  "Search apps and menus...": "Pesquisar apps e menus...",
  "Workspace background & glass": "Fundo e estilo do workspace",

  // Core Apps
  "Discuss": "Conversas",
  "Purchase": "Compras",
  "Inventory": "Estoque",
  "Accounting": "Contabilidade",
  "Contacts": "Contatos",
  "Catalog": "Catálogo",
  "Settings": "Configurações",
  "Sales": "Vendas",
  "Manufacturing": "Produção",
  "Point of Sale": "PDV",
  "Projects": "Projetos",
  "Helpdesk": "Suporte",
  "Employees": "Colaboradores",
  "Payroll": "Folha de Pagamento",
  "Documents": "Documentos",
  "Approvals": "Aprovações",
  "Calendar": "Agenda",
  "CRM": "CRM",

  // Common Menus & Actions
  "Overview": "Visão Geral",
  "Orders": "Pedidos",
  "Requests for Quotation": "Cotações (RFQ)",
  "Purchase Orders": "Pedidos de Compra",
  "Vendors": "Fornecedores",
  "Customers": "Clientes",
  "Products": "Produtos",
  "Product Variants": "Variantes de Produto",
  "Reporting": "Relatórios",
  "Configuration": "Configuração",
  "General Settings": "Configurações Gerais",
  "Users & Companies": "Usuários e Empresas",
  "Users": "Usuários",
  "Companies": "Empresas",
  "Themes": "Temas",
  "Apps": "Aplicativos",
  "Receipts": "Recebimentos",
  "Deliveries": "Expedições",
  "Transfers": "Transferências",
  "Stock": "Estoque",
  "Invoices": "Faturas",
  "Bills": "Contas a Pagar",
  "Payments": "Pagamentos",
  "Journals": "Diários",
  "Chart of Accounts": "Plano de Contas",
  "Taxes": "Impostos",
  "Tax groups": "Grupos de Impostos",
  "Payment Terms": "Condições de Pagamento",
  "Fiscal Periods": "Períodos Fiscais",
  "Ledgers": "Livros Contábeis",
  "Account Tags": "Marcadores Contábeis",
  "Activities": "Atividades",
  "Main Company": "Empresa Principal",

  // Toolbar, Buttons & Controls
  "New": "Novo",
  "Create": "Criar",
  "Save": "Salvar",
  "Discard": "Descartar",
  "Edit": "Editar",
  "Delete": "Excluir",
  "Duplicate": "Duplicar",
  "Confirm": "Confirmar",
  "Cancel": "Cancelar",
  "Close": "Fechar",
  "Apply": "Aplicar",
  "Reset": "Redefinir",
  "Search…": "Pesquisar…",
  "Search...": "Pesquisar...",
  "Filters": "Filtros",
  "Group By": "Agrupar por",
  "Favorites": "Favoritos",
  "Actions": "Ações",
  "Action": "Ação",
  "Print": "Imprimir",
  "Export": "Exportar",
  "Import": "Importar",
  "Refresh": "Atualizar",
  "Back": "Voltar",
  "Next": "Próximo",
  "Previous": "Anterior",
  "Add a line": "Adicionar linha",
  "Add a section": "Adicionar seção",
  "Add a note": "Adicionar observação",
  "Send message": "Enviar mensagem",
  "Log note": "Registrar nota",
  "Schedule activity": "Agendar atividade",
  "Attach": "Anexar",
  "Follow": "Seguir",
  "Following": "Seguindo",

  // States & Badges
  "Draft": "Rascunho",
  "Posted": "Lançado",
  "Done": "Concluído",
  "Confirmed": "Confirmado",
  "Cancelled": "Cancelado",
  "Paid": "Pago",
  "Not Paid": "Em aberto",
  "In Payment": "Em pagamento",
  "Partial": "Parcial",
  "Open": "Aberto",
  "Ready": "Pronto",
  "Waiting": "Aguardando",
  "Active": "Ativo",
  "Archived": "Arquivado",

  // Common Fields & Columns
  "Name": "Nome",
  "Reference": "Referência",
  "Description": "Descrição",
  "Date": "Data",
  "Order Date": "Data do Pedido",
  "Due Date": "Vencimento",
  "Status": "Situação",
  "State": "Situação",
  "Company": "Empresa",
  "Partner": "Parceiro",
  "Vendor": "Fornecedor",
  "Customer": "Cliente",
  "Product": "Produto",
  "Quantity": "Quantidade",
  "Unit Price": "Preço Unitário",
  "Subtotal": "Subtotal",
  "Total": "Total",
  "Currency": "Moeda",
  "Email": "E-mail",
  "Phone": "Telefone",
  "Mobile": "Celular",
  "Address": "Endereço",
  "Country": "País",
  "Notes": "Observações",
  "Internal Notes": "Notas Internas",
  "Created on": "Criado em",
  "Updated on": "Atualizado em",
  "Purchase Overview": "Visão Geral de Compras",
  "Purchase Analysis": "Análise de Compras",
  "No records found": "Nenhum registro encontrado",
  "Loading…": "Carregando…",
  "Loading...": "Carregando...",
};

const translatedNodes = new WeakMap<Text, string>();

function translateTextValue(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const hit = PT_BR_EXACT[trimmed];
  if (!hit) return null;
  return raw.replace(trimmed, hit);
}

function applyPtBr(root: Node): void {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node: Node | null;
  while ((node = walker.nextNode())) {
    const textNode = node as Text;
    const parent = textNode.parentElement;
    if (!parent) continue;
    const tag = parent.tagName;
    if (tag === "SCRIPT" || tag === "STYLE" || tag === "TEXTAREA" || parent.isContentEditable) {
      continue;
    }
    const current = textNode.nodeValue ?? "";
    if (translatedNodes.get(textNode) === current) continue;
    const next = translateTextValue(current);
    if (next !== null && next !== current) {
      textNode.nodeValue = next;
      translatedNodes.set(textNode, next);
    }
  }

  if (root instanceof Element || root instanceof Document) {
    const els = root.querySelectorAll("[placeholder], [title], [aria-label]");
    for (const el of els) {
      for (const attr of ["placeholder", "title", "aria-label"]) {
        const val = el.getAttribute(attr);
        if (!val) continue;
        const next = translateTextValue(val);
        if (next !== null && next !== val) {
          el.setAttribute(attr, next);
        }
      }
    }
  }
}

function bootstrapSupraBrand(): void {
  if (typeof document === "undefined") return;
  document.documentElement.lang = "pt-BR";
  if (document.title === "ERPForAll") {
    document.title = "SUPRA ERP";
  }

  let scheduled = false;
  const run = () => {
    scheduled = false;
    applyPtBr(document.body ?? document.documentElement);
  };
  const schedule = () => {
    if (!scheduled) {
      scheduled = true;
      requestAnimationFrame(run);
    }
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", run, { once: true });
  } else {
    run();
  }

  const observer = new MutationObserver(schedule);
  observer.observe(document.documentElement, {
    childList: true,
    subtree: true,
    characterData: true,
  });
}

bootstrapSupraBrand();
