static class Sample
{
    // Datos ficticios confinados a la conexión SQLite en memoria.
    public const string Data = """
        CREATE TABLE Customers (Id INTEGER PRIMARY KEY, Name TEXT, City TEXT);
        INSERT INTO Customers VALUES
          (1,'Ana Torres','Monterrey'), (2,'Luis Herrera','Guadalajara'),
          (3,'Sofía Vargas','Puebla'), (4,'Diego Castro','Querétaro'),
          (5,'Valeria Mendoza','Mexico City'), (6,'Emilio Ramos','Mérida'),
          (7,'Mariana Silva','Toluca'), (8,'Daniel Cruz','León'),
          (9,'Andrea Luna','Chihuahua'), (10,'Raúl Flores','Tijuana');
        CREATE TABLE Products (Id INTEGER PRIMARY KEY, Product TEXT, Price REAL);
        INSERT INTO Products VALUES (1,'Keyboard',1350.00),(2,'Monitor',6899.00),
          (3,'Headphones',1299.50),(4,'Camera',2799.00),(5,'Mouse',549.90);
        CREATE TABLE Orders (Id INTEGER PRIMARY KEY, CustomerId INTEGER REFERENCES Customers(Id), ProductId INTEGER REFERENCES Products(Id),
          Quantity INTEGER, OrderDate TEXT, Status TEXT);
        WITH RECURSIVE serie(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM serie WHERE n < 59)
        INSERT INTO Orders
          SELECT 1084-n, n%10+1, (n*7)%5+1, 1+n%3, date('2026-12-18','-'||n||' days'),
                 CASE n%4 WHEN 0 THEN 'Shipped' WHEN 2 THEN 'Pending' ELSE 'Delivered' END
          FROM serie;
        CREATE VIEW Sales AS
          SELECT p.Id AS OrderID, c.Name AS Customer, c.City, a.Product,
                 p.OrderDate, p.Status, ROUND(p.Quantity*a.Price,2) AS Total
          FROM Orders AS p JOIN Customers AS c ON p.CustomerId=c.Id
          JOIN Products AS a ON p.ProductId=a.Id;
        """;
}
