#include <iostream>
#include <thread>
#include "GameServer.h"
#include "CommandParser.h"

void GameServer::print(std::string text)
{
  if (opt.console)
  {
    std::cout << text;
  }
}

GameServer::GameServer(ServerOpts &opt)
  : opt(opt)
{
  if (!opt.console)
    std::cout << "Console is disabled.\n";

  std::thread([&]{
      processConsoleInput();
  }).detach();

  print("Server started\n");
}

void GameServer::run(std::atomic<bool> &stop)
{
  running.store(true);

  while (!stop.load() && running.load())
  {
    executeCommands();
  }

  print("Server stopped\n");
  running.store(false);
}

void GameServer::pushCommand(Command command)
{
  commandsQueue.push(command);
}

void GameServer::executeCommands()
{
  while (!commandsQueue.empty())
  {
    Command cmd = commandsQueue.front();
    commandsQueue.pop();

    switch (cmd.command)
    {
      case CommandToken::EXIT:
        running.store(false);
        break;
      case CommandToken::SAY:
        print(cmd.args + "\n");
        break;
    }
  }
}

void GameServer::processConsoleInput()
{
  std::string line;
  while (running.load() && std::getline(std::cin, line))
  {
    pushCommand(parseCommand(line));
  }
}
