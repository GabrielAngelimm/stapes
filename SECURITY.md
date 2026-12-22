# Segurança

*[In English](#in-english)*

Achou uma falha que alguém poderia usar contra quem tem o Stapes? Conte em [um relato privado](https://github.com/GabrielAngelimm/stapes/security/advisories/new), e não numa issue, que qualquer pessoa lê. É preciso ter uma conta no GitHub.

Diga a versão do Stapes, que aparece em **Ajustes**, o que a falha permite e como repetir. A conversa continua no próprio relato. Quando a correção sair, ele pode ser publicado, com o seu nome se você quiser.

Só a [última versão](https://github.com/GabrielAngelimm/stapes/releases/latest) recebe correções.

## O que o Stapes promete

Uma falha é qualquer coisa que quebre uma destas frases:

- Ele roda com as permissões de quem o abriu, e nunca pede administrador, nem para instalar.
- Ele não usa a internet. O som de um jogo é medido e mostrado, e nunca gravado.
- Ele não injeta código em um jogo nem lê a memória dele.
- Só programas da mesma pessoa conseguem falar com o motor ([como](docs/adr/0006-ipc-pipe-json.md)).
- O instalador publicado foi gerado pelo GitHub a partir deste código, e dá para conferir:

```powershell
gh attestation verify Stapes-1.0.0-setup.exe --repo GabrielAngelimm/stapes
```

## In English

Please report a vulnerability through [a private report](https://github.com/GabrielAngelimm/stapes/security/advisories/new), not a public issue. Tell which version of Stapes you have, what the flaw allows and how to reproduce it. English is fine. Only the latest version gets fixes.
