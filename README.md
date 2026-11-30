Fase 1: Fundação e distribuição (MVP utilizável)
O objetivo é eliminar cópia manual de arquivos entre agentes.

Criar o repositório com estrutura fixa: skills/always-on/, skills/core/, skills/domain/ e um manifest.yaml na raiz mapeando versões e donos.

Implementar o CLI (skillctl) com quatro comandos: init, sync, list e validate.

Fazer o sync resolver 3 camadas de configuração (global do usuário, configuração do repositório atual e override local), onde camadas inferiores apenas adicionam skills e nunca removem as obrigatórias.

Mapear a saída do sync para os diretórios esperados por cada agente (.claude/skills/, .agents/skills/, etc.) usando cópia controlada ou symlink.

Fase 2: Qualidade, linter e evals
O objetivo é garantir que cada skill realmente melhore o agente em vez de adicionar ruído.

Linter no CI: Validar sintaxe YAML, presença de name e description, limite rígido de 150 tokens na description (esse teto garante que 50 skills consumam no máximo 7.500 tokens no início da sessão), passos numerados e seção explícita de tratamento de erro.

Teste de roteamento: Criar um arquivo JSON com 20 a 30 prompts reais e a skill esperada para cada um. O CI roda um modelo rápido e barato para verificar se a seleção bate; se uma nova skill roubar o gatilho de outra, o PR é bloqueado.

Ablation enxuto: Para skills críticas (core), rodar 5 a 10 casos em ambiente limpo com e sem a skill, comparando taxa de sucesso, número de chamadas de ferramenta e tempo total. Se a skill não reduzir erro ou tempo, ela não vai para core.

Fase 3: Observabilidade leve e feedback
O objetivo é saber o que funciona em uso real sem montar infraestrutura pesada.

Configurar hooks nos agentes para gravar eventos em um arquivo JSONL ou SQLite local (skill_name, timestamp, tool_calls, duration_ms, exit_status). Isso dispensa servidor OpenTelemetry no começo e mantém os dados na máquina.

Criar a skill log-papercut na pasta always-on: quando o agente encontrar uma instrução ambígua ou ferramenta quebrada, ele gera um relatório estruturado local ou abre uma issue no Git.

Adicionar a skill find-skills apenas quando o catálogo passar de 30 skills, evitando carregar metadados desnecessários em projetos pequenos.

Fase 4: Code Mode e isolamento de segurança
O objetivo é reduzir custo de tokens em tarefas determinísticas sem comprometer a máquina do usuário.

Mover operações repetitivas (queries SQL, chamadas de API, formatação de payloads) para scripts/ acionados pelo agente, evitando carregar dezenas de definições de ferramentas no contexto.

Introduzir um skills.lock com hash SHA-256 de cada arquivo em scripts/. O CLI recusa sincronizar ou executar qualquer script cujo hash não bata com o lockfile aprovado em revisão.

Executar scripts via container leve (Docker) ou sandbox restrito, montando apenas o diretório de trabalho necessário e injetando credenciais com escopo mínimo via gateway local, nunca herdando o ambiente completo do host.
